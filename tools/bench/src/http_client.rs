//! A blocking HTTP/1.1 client, on the standard library only.
//!
//! The soak harness talks to the running server with it. The server's guard
//! (origin, cookie) is satisfied by the headers the caller hands over, so the
//! client sends exactly those plus the `Host` it has to name.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

/// The biggest body the client reads. A `Content-Length` above it belongs to
/// a broken or hostile answer, not to a real one.
const MAX_BODY: usize = 64 * 1024 * 1024;

/// One request to `127.0.0.1:<port>`.
#[derive(Debug, Clone)]
pub struct HttpRequest<'a> {
    /// `GET` or `POST`.
    pub method: &'a str,
    /// The path, beginning with a slash.
    pub path: &'a str,
    /// The JSON body, when there is one.
    pub body: Option<&'a str>,
    /// The `Content-Type` of the body.
    pub content_type: Option<&'a str>,
    /// The `Origin` the server's guard checks.
    pub origin: Option<&'a str>,
    /// The `Cookie` the server's guard checks.
    pub cookie: Option<&'a str>,
}

/// What the server answered.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// The first header with this name, matched without regard to case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The body as text. A body that is not UTF-8 comes back lossy, because a
    /// text answer is the only thing the harness reads.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Why a request did not produce a response.
#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("the connection failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("the answer is not a usable HTTP response: {0}")]
    Protocol(String),
}

/// Sends one request to `127.0.0.1:<port>` and reads the whole answer.
///
/// The body is read to the end whatever the framing is: a `Content-Length`, a
/// chunked body, or a connection the server closes to mark the end.
pub fn request(port: u16, ask: &HttpRequest<'_>) -> Result<HttpResponse, HttpError> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    let head = head(port, ask);
    stream.write_all(head.as_bytes())?;
    if let Some(body) = ask.body {
        stream.write_all(body.as_bytes())?;
    }
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let (status, headers) = read_head(&mut reader)?;
    let body = read_body(&mut reader, &headers)?;
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

/// The request head: the request line, the headers the caller gave, the
/// `Host` the answer has to name, and the framing the body needs.
fn head(port: u16, ask: &HttpRequest<'_>) -> String {
    let mut head = format!("{} {} HTTP/1.1\r\n", ask.method, ask.path);
    head.push_str(&format!("Host: 127.0.0.1:{port}\r\n"));
    if let Some(content_type) = ask.content_type {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    if let Some(origin) = ask.origin {
        head.push_str(&format!("Origin: {origin}\r\n"));
    }
    if let Some(cookie) = ask.cookie {
        head.push_str(&format!("Cookie: {cookie}\r\n"));
    }
    if let Some(body) = ask.body {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("Connection: close\r\n\r\n");
    head
}

/// Reads the status line and the headers, up to the empty line that ends them.
fn read_head(reader: &mut impl BufRead) -> Result<(u16, Vec<(String, String)>), HttpError> {
    let status = parse_status(&read_line(reader)?)?;
    let mut headers = Vec::new();
    loop {
        let line = read_line(reader)?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    Ok((status, headers))
}

/// The status code of a status line such as `HTTP/1.1 200 OK`.
fn parse_status(line: &str) -> Result<u16, HttpError> {
    let mut parts = line.split_whitespace();
    let version = parts
        .next()
        .ok_or_else(|| HttpError::Protocol("the status line is empty".to_owned()))?;
    if !version.starts_with("HTTP/") {
        return Err(HttpError::Protocol(format!(
            "the status line does not start with HTTP: {line}"
        )));
    }
    let code = parts
        .next()
        .ok_or_else(|| HttpError::Protocol(format!("the status line has no code: {line}")))?;
    code.parse::<u16>()
        .map_err(|_| HttpError::Protocol(format!("the status code is not a number: {code}")))
}

/// Reads the body, whatever framing the answer used.
fn read_body(
    reader: &mut impl BufRead,
    headers: &[(String, String)],
) -> Result<Vec<u8>, HttpError> {
    if headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
    }) {
        return read_chunked(reader);
    }
    if let Some(length) = content_length(headers) {
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        return Ok(body);
    }
    let mut body = Vec::new();
    reader.read_to_end(&mut body)?;
    Ok(body)
}

/// The `Content-Length` of the answer, if it has one that is usable.
fn content_length(headers: &[(String, String)]) -> Option<usize> {
    let value = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| value)?;
    let length: usize = value.parse().ok()?;
    Some(length.min(MAX_BODY))
}

/// Reads a chunked body: a size line, that many bytes, and the end marker.
fn read_chunked(reader: &mut impl BufRead) -> Result<Vec<u8>, HttpError> {
    let mut body = Vec::new();
    loop {
        let line = read_line(reader)?;
        let size_text = line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16).map_err(|_| {
            HttpError::Protocol(format!("the chunk size is not hexadecimal: {size_text}"))
        })?;
        if size == 0 {
            // The trailer lines end with an empty line.
            loop {
                if read_line(reader)?.is_empty() {
                    break;
                }
            }
            return Ok(body);
        }
        if body.len() + size > MAX_BODY {
            return Err(HttpError::Protocol(format!(
                "the body is bigger than {MAX_BODY} bytes"
            )));
        }
        let mut chunk = vec![0; size];
        reader.read_exact(&mut chunk)?;
        body.extend_from_slice(&chunk);
        // The chunk is followed by its own CRLF.
        read_line(reader)?;
    }
}

/// Reads one line without its line ending. An answer that ends early is an
/// error, not an empty line.
pub(crate) fn read_line(reader: &mut impl BufRead) -> Result<String, HttpError> {
    let mut line = String::new();
    let read = reader.read_line(&mut line)?;
    if read == 0 {
        return Err(HttpError::Protocol(
            "the answer ended before it was complete".to_owned(),
        ));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    /// A server that takes one request, hands it over, and answers with the
    /// given bytes.
    fn answer_once(answer: String) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let (sender, seen) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            let mut request = String::new();
            loop {
                let mut line = String::new();
                let read = reader.read_line(&mut line).expect("read");
                if read == 0 {
                    break;
                }
                request.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            sender.send(request).expect("send");
            stream.write_all(answer.as_bytes()).expect("write");
            stream.flush().expect("flush");
        });
        (port, seen)
    }

    fn plain<'a>(method: &'a str, path: &'a str) -> HttpRequest<'a> {
        HttpRequest {
            method,
            path,
            body: None,
            content_type: None,
            origin: None,
            cookie: None,
        }
    }

    #[test]
    fn the_client_sends_the_headers_it_is_given() {
        let (port, seen) = answer_once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_owned());
        let ask = HttpRequest {
            method: "POST",
            path: "/api/sessions",
            body: Some("{\"a\":1}"),
            content_type: Some("application/json"),
            origin: Some("http://127.0.0.1:5173"),
            cookie: Some("lumingo_session=abc123"),
        };
        let response = request(port, &ask).expect("answer");
        assert_eq!(response.status, 200);

        let head = seen.recv().expect("seen");
        assert!(
            head.starts_with("POST /api/sessions HTTP/1.1\r\n"),
            "the request line is wrong: {head}"
        );
        assert!(
            head.contains(&format!("Host: 127.0.0.1:{port}\r\n")),
            "the host is wrong: {head}"
        );
        assert!(
            head.contains("Content-Type: application/json\r\n"),
            "the content type is missing: {head}"
        );
        assert!(
            head.contains("Origin: http://127.0.0.1:5173\r\n"),
            "the origin is missing: {head}"
        );
        assert!(
            head.contains("Cookie: lumingo_session=abc123\r\n"),
            "the cookie is missing: {head}"
        );
        assert!(
            head.contains("Content-Length: 7\r\n"),
            "the body length is wrong: {head}"
        );
    }

    #[test]
    fn a_response_carries_its_status_and_body() {
        let (port, _seen) = answer_once(
            "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nX-Trace: abc\r\nContent-Length: 12\r\n\r\n{\"ok\":true}\n"
                .to_owned(),
        );
        let response = request(port, &plain("POST", "/api/sessions")).expect("answer");
        assert_eq!(response.status, 201);
        assert_eq!(response.header("content-type"), Some("application/json"));
        assert_eq!(response.header("X-Trace"), Some("abc"));
        assert_eq!(response.header("X-Absent"), None);
        assert_eq!(response.text(), "{\"ok\":true}\n");
    }

    #[test]
    fn a_chunked_body_is_decoded() {
        let first = "data: {\"a\":1}\r\n\r\n";
        let (port, _seen) = answer_once(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{first}\r\n3\r\nabc\r\n0\r\n\r\n",
            first.len()
        ));
        let response = request(port, &plain("GET", "/api/stream")).expect("answer");
        assert_eq!(response.status, 200);
        assert_eq!(response.header("content-type"), Some("text/event-stream"));
        assert_eq!(response.text(), "data: {\"a\":1}\r\n\r\nabc");
    }

    #[test]
    fn a_body_without_a_length_is_read_to_the_end() {
        let (port, _seen) = answer_once(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\nuntil the end".to_owned(),
        );
        let response = request(port, &plain("GET", "/api/text")).expect("answer");
        assert_eq!(response.status, 200);
        assert_eq!(response.text(), "until the end");
    }
}

//! A stub provider on `127.0.0.1`, so the soak harness can run without the
//! owner's key or quota.
//!
//! It answers one path, `POST /chat/completions`, the way an OpenAI-compatible
//! gateway does: the same body shape for a normal answer, and a server-sent
//! event stream when the request asks for one. The key is a constant in this
//! file, not a secret.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use serde_json::{Value, json};

/// The key the stub accepts. It is a constant, never a secret.
pub const STUB_KEY: &str = "soak-stub-key";

/// The model the stub answers as.
pub const STUB_MODEL: &str = "soak-stub";

/// The only path the stub answers.
const STUB_PATH: &str = "/chat/completions";

/// The biggest body the stub reads.
const MAX_BODY: usize = 8 * 1024 * 1024;

/// Why the stub could not start or read a request.
#[derive(Debug, thiserror::Error)]
pub enum StubError {
    #[error("the connection failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("the request is not usable: {0}")]
    Protocol(String),
}

/// A running stub, listening on a loopback port of its own.
#[derive(Debug)]
pub struct StubProvider {
    port: u16,
    base_url: String,
    requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl StubProvider {
    /// Binds `127.0.0.1:0` and serves the stub in the background.
    pub fn start() -> Result<Self, StubError> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let requests = Arc::clone(&requests);
            let stop = Arc::clone(&stop);
            thread::spawn(move || accept(listener, requests, stop))
        };
        Ok(Self {
            port,
            base_url: format!("http://127.0.0.1:{port}"),
            requests,
            stop,
            worker: Some(worker),
        })
    }

    /// The address the client appends `/chat/completions` to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The port the stub listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// How many requests the stub has answered.
    pub fn request_count(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

impl Drop for StubProvider {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // One connection is what it takes to wake the accept up.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// The four settings that point a child process at this stub.
pub fn stub_env(port: u16) -> Vec<(String, String)> {
    vec![
        ("TUTOR_LLM_PROTOCOL".to_owned(), "openai_chat".to_owned()),
        (
            "TUTOR_LLM_BASE_URL".to_owned(),
            format!("http://127.0.0.1:{port}"),
        ),
        ("TUTOR_LLM_MODEL".to_owned(), STUB_MODEL.to_owned()),
        ("TUTOR_LLM_API_KEY".to_owned(), STUB_KEY.to_owned()),
    ]
}

/// Takes one connection at a time, and gives each of them its own thread.
fn accept(listener: TcpListener, requests: Arc<AtomicUsize>, stop: Arc<AtomicBool>) {
    for stream in listener.incoming() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let Ok(stream) = stream else { break };
        let requests = Arc::clone(&requests);
        thread::spawn(move || {
            let _ = serve(stream, &requests);
        });
    }
}

/// Answers one request.
fn serve(mut stream: TcpStream, requests: &AtomicUsize) -> Result<(), StubError> {
    let request = read_request(&mut stream)?;
    requests.fetch_add(1, Ordering::Relaxed);
    stream.write_all(&answer(&request))?;
    stream.flush()?;
    Ok(())
}

/// One request, as it came in.
struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Reads the request head and the body that follows it.
fn read_request(stream: &mut TcpStream) -> Result<Request, StubError> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let request_line = read_line(&mut reader)?;
    let mut parts = request_line.split_whitespace().map(str::to_owned);
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    let mut headers = Vec::new();
    loop {
        let line = read_line(&mut reader)?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_BODY);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Request {
        method,
        path,
        headers,
        body,
    })
}

/// The answer to one request.
fn answer(request: &Request) -> Vec<u8> {
    if request.method != "POST" || request.path != STUB_PATH {
        return json_answer(404, "Not Found", "no_such_path");
    }
    if !authorised(request.header("authorization")) {
        return json_answer(401, "Unauthorized", "bad_key");
    }
    let body = if request.body.is_empty() {
        Value::Object(serde_json::Map::new())
    } else {
        match serde_json::from_slice::<Value>(&request.body) {
            Ok(body) => body,
            Err(_) => return json_answer(400, "Bad Request", "invalid_json"),
        }
    };

    let content = match schema_of(&body) {
        Some(schema) => {
            serde_json::to_string(&synthesise(schema, schema)).unwrap_or_else(|_| "{}".to_owned())
        }
        None => "{}".to_owned(),
    };
    if body.get("stream").and_then(Value::as_bool).unwrap_or(false) {
        event_stream(&content)
    } else {
        completion(&content)
    }
}

/// The request carries the key when it carries the bearer token.
fn authorised(value: Option<&str>) -> bool {
    let Some(value) = value else { return false };
    let Some((scheme, token)) = value.split_once(' ') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("bearer") && token.trim() == STUB_KEY
}

/// The schema of the request, when it asked for a structured answer.
fn schema_of(body: &Value) -> Option<&Value> {
    body.get("response_format")?
        .get("json_schema")?
        .get("schema")
}

/// The answer of a request that wants the whole thing at once.
fn completion(content: &str) -> Vec<u8> {
    let body = json!({
        "id": "chatcmpl-soak",
        "object": "chat.completion",
        "created": 0,
        "model": STUB_MODEL,
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": content},
            "finish_reason": "stop",
        }],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
    })
    .to_string();
    framed(200, "OK", "application/json", body.as_bytes())
}

/// The answer of a request that wants the tokens as they come.
fn event_stream(content: &str) -> Vec<u8> {
    let chunk = json!({
        "id": "chatcmpl-soak",
        "object": "chat.completion.chunk",
        "created": 0,
        "model": STUB_MODEL,
        "choices": [{
            "index": 0,
            "delta": {"role": "assistant", "content": content},
            "finish_reason": Value::Null,
        }],
    });
    let stop = json!({
        "id": "chatcmpl-soak",
        "object": "chat.completion.chunk",
        "created": 0,
        "model": STUB_MODEL,
        "choices": [{
            "index": 0,
            "delta": {},
            "finish_reason": "stop",
        }],
    });
    let frames = vec![
        format!("data: {chunk}\n\n"),
        format!("data: {stop}\n\n"),
        "data: [DONE]\n\n".to_owned(),
    ];
    let mut answer = b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
    for frame in &frames {
        answer.extend_from_slice(format!("{:x}\r\n", frame.len()).as_bytes());
        answer.extend_from_slice(frame.as_bytes());
        answer.extend_from_slice(b"\r\n");
    }
    answer.extend_from_slice(b"0\r\n\r\n");
    answer
}

/// A whole answer, with its length.
fn framed(status: u16, reason: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let mut answer = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    answer.extend_from_slice(body);
    answer
}

/// The answer of a request the stub refuses.
fn json_answer(status: u16, reason: &str, code: &str) -> Vec<u8> {
    let body = json!({"error": {"code": code, "message": code}}).to_string();
    framed(status, reason, "application/json", body.as_bytes())
}

/// Builds one value that fits the schema the request carried.
///
/// Only the parts a provider is asked for are read: `type`, `enum`, `const`,
/// `properties`, `items`, `minItems`, `minLength`, `minimum`, and a `$ref`
/// into `#/$defs` or `#/definitions`.
fn synthesise(root: &Value, schema: &Value) -> Value {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        if let Some(target) = resolve(root, reference) {
            return synthesise(root, &target);
        }
    }
    if let Some(list) = schema.get("enum").and_then(Value::as_array) {
        if let Some(first) = list.first() {
            return first.clone();
        }
    }
    if let Some(value) = schema.get("const") {
        return value.clone();
    }
    match kind(schema) {
        "object" => {
            let mut object = serde_json::Map::new();
            if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
                for (name, property) in properties {
                    object.insert(name.clone(), synthesise(root, property));
                }
            }
            Value::Object(object)
        }
        "array" => {
            let count = schema.get("minItems").and_then(Value::as_u64).unwrap_or(0);
            let mut items = Vec::new();
            if let Some(item) = schema.get("items") {
                for _ in 0..count {
                    items.push(synthesise(root, item));
                }
            }
            Value::Array(items)
        }
        "string" => {
            let length = schema
                .get("minLength")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .max(1);
            Value::String("x".repeat(length as usize))
        }
        "integer" => Value::from(schema.get("minimum").and_then(Value::as_i64).unwrap_or(0)),
        "number" => Value::from(schema.get("minimum").and_then(Value::as_f64).unwrap_or(0.0)),
        "boolean" => Value::Bool(false),
        _ => Value::Null,
    }
}

/// The kind of value the schema asks for.
fn kind(schema: &Value) -> &str {
    match schema.get("type") {
        Some(Value::String(name)) => name.as_str(),
        Some(Value::Array(names)) => names
            .iter()
            .filter_map(Value::as_str)
            .find(|name| *name != "null")
            .unwrap_or("null"),
        _ => "object",
    }
}

/// The value a `$ref` points at, inside the schema that carried it.
fn resolve(root: &Value, reference: &str) -> Option<Value> {
    let path = reference.strip_prefix("#/")?;
    let mut current = root;
    for part in path.split('/') {
        current = current.get(part)?;
    }
    Some(current.clone())
}

/// Reads one line without its line ending. A request that ends early is an
/// error, not an empty line.
fn read_line(reader: &mut impl BufRead) -> Result<String, StubError> {
    let mut line = String::new();
    let read = reader.read_line(&mut line)?;
    if read == 0 {
        return Err(StubError::Protocol(
            "the request ended before it was complete".to_owned(),
        ));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Posts to the stub and hands back the status and the raw answer.
    fn post(stub: &StubProvider, authorization: Option<&str>, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", stub.port())).expect("connect");
        let mut head = format!(
            "POST {STUB_PATH} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n",
            stub.port()
        );
        if let Some(authorization) = authorization {
            head.push_str(&format!("Authorization: {authorization}\r\n"));
        }
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        ));
        stream.write_all(head.as_bytes()).expect("head");
        stream.write_all(body.as_bytes()).expect("body");
        stream.flush().expect("flush");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answer");
        let status = answer
            .split_whitespace()
            .nth(1)
            .expect("status")
            .parse::<u16>()
            .expect("status code");
        (status, answer)
    }

    /// The body of an answer, past the head.
    fn body_of(answer: &str) -> &str {
        answer.split_once("\r\n\r\n").expect("head").1
    }

    #[test]
    fn a_streaming_request_answers_an_event_stream() {
        let stub = StubProvider::start().expect("stub");
        let (status, answer) = post(
            &stub,
            Some("Bearer soak-stub-key"),
            "{\"model\":\"soak-stub\",\"stream\":true}",
        );
        assert_eq!(status, 200);
        assert!(
            answer.contains("Content-Type: text/event-stream\r\n"),
            "the stream is not an event stream: {answer}"
        );
        assert!(
            answer.contains("\"delta\""),
            "the stream has no delta chunk: {answer}"
        );
        assert!(
            answer.contains("\"content\""),
            "the delta chunk carries no content: {answer}"
        );
        assert!(
            answer.contains("\"finish_reason\":\"stop\""),
            "the stream has no stop chunk: {answer}"
        );
        assert!(
            answer.contains("data: [DONE]"),
            "the stream never ends: {answer}"
        );
        assert_eq!(stub.request_count(), 1);
    }

    #[test]
    fn a_request_without_the_key_is_refused() {
        let stub = StubProvider::start().expect("stub");
        let (status, answer) = post(&stub, None, "{\"model\":\"soak-stub\"}");
        assert_eq!(status, 401);
        assert!(
            body_of(&answer).contains("bad_key"),
            "the refusal says nothing: {answer}"
        );
        let (status, _answer) = post(&stub, Some("Bearer wrong-key"), "{}");
        assert_eq!(status, 401);
    }

    #[test]
    fn a_schema_is_answered_with_a_matching_object() {
        let stub = StubProvider::start().expect("stub");
        let body = json!({
            "model": STUB_MODEL,
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "turn",
                    "strict": true,
                    "schema": {
                        "type": "object",
                        "properties": {
                            "answer": {"type": "string"},
                            "score": {"type": "number"},
                            "passed": {"type": "boolean"},
                            "notes": {"type": "array", "items": {"type": "string"}, "minItems": 1},
                        },
                        "required": ["answer", "score", "passed", "notes"],
                        "additionalProperties": false,
                    },
                },
            },
        })
        .to_string();
        let (status, answer) = post(&stub, Some("Bearer soak-stub-key"), &body);
        assert_eq!(status, 200);
        let answer: Value = serde_json::from_str(body_of(&answer)).expect("json");
        let content = answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        let content: Value = serde_json::from_str(content).expect("the content is not JSON");
        assert_eq!(content["answer"].as_str(), Some("x"));
        assert_eq!(content["score"].as_f64(), Some(0.0));
        assert_eq!(content["passed"].as_bool(), Some(false));
        assert_eq!(content["notes"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            content.as_object().map(serde_json::Map::len),
            Some(4),
            "the answer holds more than the schema asks for: {content}"
        );
    }

    #[test]
    fn a_request_without_a_schema_is_answered_with_an_empty_object() {
        let stub = StubProvider::start().expect("stub");
        let (status, answer) = post(
            &stub,
            Some("Bearer soak-stub-key"),
            "{\"model\":\"soak-stub\"}",
        );
        assert_eq!(status, 200);
        let answer: Value = serde_json::from_str(body_of(&answer)).expect("json");
        let content = answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert_eq!(content, "{}");
        assert_eq!(answer["model"].as_str(), Some(STUB_MODEL));
    }

    #[test]
    fn another_path_is_not_answered() {
        let stub = StubProvider::start().expect("stub");
        let mut stream = TcpStream::connect(("127.0.0.1", stub.port())).expect("connect");
        let request = format!(
            "GET /models HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            stub.port()
        );
        stream.write_all(request.as_bytes()).expect("request");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("answer");
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
    }

    #[test]
    fn the_stub_env_names_the_four_settings() {
        let env = stub_env(1234);
        let names: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "TUTOR_LLM_PROTOCOL",
                "TUTOR_LLM_BASE_URL",
                "TUTOR_LLM_MODEL",
                "TUTOR_LLM_API_KEY",
            ]
        );
        let values: Vec<&str> = env.iter().map(|(_, value)| value.as_str()).collect();
        assert_eq!(values[0], "openai_chat");
        assert_eq!(values[1], "http://127.0.0.1:1234");
        assert_eq!(values[2], STUB_MODEL);
        assert_eq!(values[3], STUB_KEY);
    }
}

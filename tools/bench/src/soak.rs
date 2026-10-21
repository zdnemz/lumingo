//! The soak: drive the real server for a long time and watch its working set.
//!
//! Everything in the result file is measured. The driver starts the local stub
//! provider, starts the real `tutor-server` as a child process with its own
//! `.env` and its own data folder, holds a text-chat session open with the
//! scripted turns of the fixture, and reads the working set of the server
//! process every five seconds. What it measured is what the file says.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;
use time::OffsetDateTime;

use crate::http_client::{HttpError, HttpRequest, HttpResponse, request};
use crate::machine::MachineInfo;
use crate::memory::{WORKING_SET_INTERVAL, WorkingSetSampler, growth_percent};
use crate::profile::Profile;
use crate::result::run_id as result_run_id;
use crate::result::{BenchResult, EngineRecord, Metric, ResultError, RunState};
use crate::stats::summarize;
use crate::stub_provider::{StubProvider, stub_env};

/// The topic every soak run starts with: one fixed sentence, so two runs ask
/// the same thing. The server cuts a topic to one line of at most
/// [`MAX_TOPIC_CHARS`] characters.
pub const SOAK_TOPIC: &str = "Everyday conversations for a beginner: one short question at a time.";

/// The longest message the server accepts in one turn
/// (`crates/app-core/src/session/text.rs`).
const MAX_TURN_CHARS: usize = 2_000;

/// The longest topic the server accepts (`crates/app-core/src/api/sessions.rs`).
const MAX_TOPIC_CHARS: usize = 80;

/// The minutes the run takes its checkpoint readings at.
const CHECKPOINT_MINUTES: [u64; 3] = [10, 30, 120];

/// The growth NFR-R2 allows, in percent.
const NFR_R2_MAX_GROWTH_PERCENT: f64 = 10.0;

/// The fixture set the soak drives.
const FIXTURE_SET: &str = "soak-turns@1";

/// The engine the soak drives.
const ENGINE_ID: &str = "tutor-server";

/// How long one turn may take before the soak calls it a failure.
const TURN_TIMEOUT: Duration = Duration::from_secs(120);

/// How often the driver asks the server for its state while a turn runs.
const POLL: Duration = Duration::from_millis(200);

/// How long the server may take to say which port it bound.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(60);

/// The line the server prints when it has bound its port.
const ADDRESS_LINE: &str = "Lumingo is running at ";

/// What the `soak` command was asked to do.
#[derive(Debug, Clone)]
pub struct SoakOptions {
    /// How long the session runs, in minutes.
    pub minutes: u64,
    /// Where the result file is written.
    pub out: PathBuf,
    /// The server to drive.
    pub server_bin: PathBuf,
    /// The tag the result carries.
    pub profile: Profile,
    /// The seconds between two turns.
    pub pace_seconds: u64,
    /// The scripted turns the session sends.
    pub turns_file: PathBuf,
    /// Where the run keeps its own `.env` and its own data folder. `None`
    /// means [`default_work_dir`].
    pub work_dir: Option<PathBuf>,
}

/// What one soak run measured.
#[derive(Debug, Clone, Default)]
pub struct SoakMeasurement {
    /// Every working-set reading of the run, oldest first, in MB.
    pub samples: Vec<f64>,
    /// The first reading at or after each minute the run reached.
    pub checkpoints: BTreeMap<u64, f64>,
    /// The turns that ran to the end.
    pub turns_completed: u64,
    /// The turns that did not complete.
    pub turn_failures: u64,
    /// How long the session ran, in minutes.
    pub session_minutes: f64,
}

/// What the run left behind.
#[derive(Debug, Clone)]
pub struct SoakOutcome {
    /// The result file that was written.
    pub result_path: PathBuf,
    /// The growth of the working set, in percent.
    pub growth_percent: f64,
    /// Whether the growth stayed under the NFR-R2 limit.
    pub met: bool,
}

/// Why a soak did not finish.
#[derive(Debug, thiserror::Error)]
pub enum SoakError {
    #[error("could not use {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not use the network: {0}")]
    Net(#[from] std::io::Error),
    #[error("could not talk to the server: {0}")]
    Http(#[from] HttpError),
    #[error("the server answered {status} to {what}: {body}")]
    Api {
        what: String,
        status: u16,
        body: String,
    },
    #[error("the answer of the server is not usable: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the server did not start: {0}")]
    Server(String),
    #[error("the turns file {path} holds no line to send")]
    EmptyFixture { path: PathBuf },
    #[error("the {what} is longer than the {limit} characters the server accepts")]
    TooLong { what: String, limit: usize },
    #[error("the soak did not finish: {0}")]
    Run(String),
    #[error("the result is not valid: {0}")]
    Result(#[from] ResultError),
}

/// Where a soak keeps its work directory when the caller names none.
///
/// `/var/tmp` and not `/tmp`, because a session restart can wipe `/tmp` and a
/// two hour run is worth keeping.
pub fn default_work_dir(run_id: &str) -> PathBuf {
    let root = if cfg!(windows) {
        std::env::temp_dir()
    } else {
        PathBuf::from("/var/tmp")
    };
    root.join("lumingo-soak").join(run_id)
}

/// Builds the result of a soak run: the measured numbers and nothing else.
///
/// The metric keys are pinned: eight are always there, and one more for every
/// minute the run reached.
pub fn build_result(
    measurement: &SoakMeasurement,
    machine: MachineInfo,
    run_id: &str,
    profile: Profile,
    engine_version: &str,
) -> Result<BenchResult, ResultError> {
    let summary = summarize(&measurement.samples).ok_or_else(|| {
        ResultError::Invalid("the run took no usable working-set reading".to_owned())
    })?;
    let end = *measurement
        .samples
        .last()
        .ok_or_else(|| ResultError::Invalid("the run took no working-set reading".to_owned()))?;
    let peak = measurement
        .samples
        .iter()
        .copied()
        .reduce(f64::max)
        .ok_or_else(|| ResultError::Invalid("the run took no working-set reading".to_owned()))?;
    // The baseline is the minute-ten reading when the run reached minute ten,
    // and the first reading of the run when it did not.
    let baseline = measurement
        .checkpoints
        .get(&10)
        .copied()
        .or_else(|| measurement.samples.first().copied())
        .ok_or_else(|| ResultError::Invalid("the run took no working-set reading".to_owned()))?;

    let threads = machine.logical_processors;
    let mut metrics = BTreeMap::new();
    metrics.insert("rss_at_end_mb".to_owned(), Metric::Number(end));
    metrics.insert("rss_baseline_mb".to_owned(), Metric::Number(baseline));
    metrics.insert("rss_peak_mb".to_owned(), Metric::Number(peak));
    metrics.insert("rss_samples_mb".to_owned(), Metric::Distribution(summary));
    metrics.insert(
        "working_set_growth_percent".to_owned(),
        Metric::Number(growth_percent(baseline, end)),
    );
    metrics.insert(
        "turns_completed".to_owned(),
        Metric::Number(measurement.turns_completed as f64),
    );
    metrics.insert(
        "turn_failures".to_owned(),
        Metric::Number(measurement.turn_failures as f64),
    );
    metrics.insert(
        "session_minutes".to_owned(),
        Metric::Number(measurement.session_minutes),
    );
    for (minute, reading) in &measurement.checkpoints {
        metrics.insert(
            format!("rss_at_minute_{minute}_mb"),
            Metric::Number(*reading),
        );
    }

    Ok(BenchResult {
        suite: "soak".to_owned(),
        run_id: run_id.to_owned(),
        profile,
        machine,
        engine: EngineRecord {
            id: ENGINE_ID.to_owned(),
            version: engine_version.to_owned(),
            model_sha256: None,
            quantization: None,
            threads,
        },
        state: RunState::Warm,
        fixture_set: FIXTURE_SET.to_owned(),
        samples: measurement.samples.len(),
        metrics,
    })
}

/// Runs the soak: the server, the session, the turns, the readings, the file.
pub fn run(options: &SoakOptions) -> Result<SoakOutcome, SoakError> {
    let id = result_run_id(OffsetDateTime::now_utc());
    let work_dir = options
        .work_dir
        .clone()
        .unwrap_or_else(|| default_work_dir(&id));
    let run_dir = work_dir.join("run");
    let data_dir = work_dir.join("data");
    std::fs::create_dir_all(&run_dir).map_err(|source| SoakError::Io {
        path: run_dir.clone(),
        source,
    })?;
    std::fs::create_dir_all(&data_dir).map_err(|source| SoakError::Io {
        path: data_dir.clone(),
        source,
    })?;

    let turns = read_turns(&options.turns_file)?;
    let repo = std::env::current_dir().map_err(|source| SoakError::Io {
        path: PathBuf::from("the working directory"),
        source,
    })?;

    // The stub stands in for the provider: no key of the owner is needed, and
    // none is read.
    let stub = StubProvider::start()?;
    let env = stub_env(stub.port());
    write_env(&run_dir.join(".env"), &env)?;

    println!("soak: work directory {}", work_dir.display());
    println!("soak: stub provider on {}", stub.base_url());

    let mut server = start_server(&options.server_bin, &run_dir, &data_dir, &repo, &env)?;
    let port = server.port()?;
    println!("soak: the server is running on port {port}");

    let sampler = Sampler::start(server.pid());
    let cookie = session_cookie(port)?;
    let session = start_session(port, &cookie)?;
    println!("soak: session {} started", session.id);

    let session_started = Instant::now();
    let deadline = session_started + Duration::from_secs(options.minutes.saturating_mul(60));

    // The tutor speaks first: that opening turn has to end before the soak
    // may send a turn of its own.
    let opening = wait_for_turn(port, &cookie, 1, 0)?;
    if !opening.completed {
        return Err(SoakError::Run(format!(
            "the opening turn did not complete: {}",
            opening.reason.unwrap_or_default()
        )));
    }
    let mut completed = 1u64;
    let mut failures = 0u64;
    let mut before = opening.turns_completed;
    let mut index = 0usize;

    while Instant::now() < deadline {
        let line = turns[index % turns.len()].clone();
        index += 1;
        let body = json!({ "text": line }).to_string();
        let accepted: TurnAccepted = decode(
            &call(
                port,
                "POST",
                &format!("/api/sessions/{}/text", session.id),
                Some(&body),
                Some(&cookie),
            )?,
            "POST /api/sessions/{id}/text",
        )?;
        let outcome = wait_for_turn(port, &cookie, accepted.turn, before)?;
        if outcome.completed {
            completed += 1;
        } else {
            failures += 1;
            println!(
                "soak: a turn did not complete: {}",
                outcome.reason.unwrap_or_default()
            );
            resume(port, &cookie, session.id)?;
        }
        before = outcome.turns_completed;
        println!(
            "soak: {} min elapsed, {} turns done, {} failed, working set {:.1} MB",
            session_started.elapsed().as_secs_f64() / 60.0,
            completed,
            failures,
            sampler.last_reading().unwrap_or_default()
        );
        let pace = Duration::from_secs(options.pace_seconds);
        let left = deadline.saturating_duration_since(Instant::now());
        thread::sleep(pace.min(left));
    }

    // The session ends before the server does, so the last reading is of a
    // server that is still there.
    let stop_body = json!({ "cancel": false }).to_string();
    if let Err(error) = call(
        port,
        "POST",
        &format!("/api/sessions/{}/stop", session.id),
        Some(&stop_body),
        Some(&cookie),
    ) {
        println!("soak: the session was not stopped cleanly: {error}");
    }
    let readings = sampler.stop();
    server.stop();

    let session_minutes = session_started.elapsed().as_secs_f64() / 60.0;
    let measurement = SoakMeasurement {
        samples: readings.iter().map(|(_, value)| *value).collect(),
        checkpoints: checkpoints(&readings),
        turns_completed: completed,
        turn_failures: failures,
        session_minutes,
    };
    let machine = MachineInfo::detect();
    let version = server_version(&options.server_bin);
    let result = build_result(&measurement, machine, &id, options.profile, &version)?;
    let growth = metric_number(&result, "working_set_growth_percent").unwrap_or_default();
    let path = result.write_to(&options.out)?;

    let met = growth < NFR_R2_MAX_GROWTH_PERCENT;
    println!("soak: wrote {}", path.display());
    println!(
        "soak: the working set grew {growth:.2}% from the baseline of {:.1} MB to {:.1} MB",
        metric_number(&result, "rss_baseline_mb").unwrap_or_default(),
        metric_number(&result, "rss_at_end_mb").unwrap_or_default()
    );
    if met {
        println!("soak: NFR-R2 is met: the growth is below {NFR_R2_MAX_GROWTH_PERCENT}%.");
    } else {
        println!(
            "soak: NFR-R2 is NOT met: the growth is {growth:.2}%, at or above {NFR_R2_MAX_GROWTH_PERCENT}%."
        );
    }
    Ok(SoakOutcome {
        result_path: path,
        growth_percent: growth,
        met,
    })
}

/// The session as the server shows it.
#[derive(Debug, Deserialize)]
pub(crate) struct SessionView {
    pub(crate) id: i64,
    #[serde(default)]
    #[allow(dead_code)]
    life: String,
    #[serde(default)]
    #[allow(dead_code)]
    turn_state: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    turns_completed: u32,
    #[serde(default)]
    #[allow(dead_code)]
    turn: u64,
}

/// The answer of a turn the server accepted.
#[derive(Debug, Deserialize)]
pub(crate) struct TurnAccepted {
    pub(crate) turn: u64,
}

/// The state of the program at one moment.
#[derive(Debug, Deserialize)]
struct Snapshot {
    #[serde(default)]
    active_session: Option<ActiveSession>,
}

/// The session that is running.
#[derive(Debug, Deserialize)]
struct ActiveSession {
    life: String,
    #[serde(default)]
    turn_state: Option<String>,
    #[serde(default)]
    turns_completed: u32,
    #[serde(default)]
    turn: u64,
}

/// How a turn ended.
#[derive(Debug)]
pub(crate) struct TurnOutcome {
    /// Whether the turn ran to the end.
    pub(crate) completed: bool,
    /// Why it did not, when it did not.
    pub(crate) reason: Option<String>,
    /// How many turns had finished when this one ended.
    pub(crate) turns_completed: u32,
}

/// The server the soak drives.
pub(crate) struct ServerProcess {
    child: Child,
    lines: mpsc::Receiver<String>,
    stderr: Arc<Mutex<Vec<String>>>,
    port: Option<u16>,
}

impl ServerProcess {
    /// The port the server really bound. The server walks to the next free
    /// port when the one it was given is taken, so its own line is the truth.
    pub(crate) fn port(&mut self) -> Result<u16, SoakError> {
        if let Some(port) = self.port {
            return Ok(port);
        }
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    if let Some(port) = port_in_line(&line) {
                        self.port = Some(port);
                        return Ok(port);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(SoakError::Server(format!(
                        "the server did not say which port it bound. {}",
                        self.last_errors()
                    )));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(SoakError::Server(format!(
                        "the server stopped before it said which port it bound. {}",
                        self.last_errors()
                    )));
                }
            }
        }
    }

    /// The pid of the server process: the one whose working set is measured.
    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    /// The last lines the server wrote to its error stream.
    pub(crate) fn last_errors(&self) -> String {
        let lines = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        lines.join(" | ")
    }

    /// Stops the server. It is stopped however the run ends.
    pub(crate) fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The working-set readings of the server, taken while it runs.
struct Sampler {
    stop: Arc<AtomicBool>,
    readings: Arc<Mutex<Vec<(Duration, f64)>>>,
    handle: Option<JoinHandle<()>>,
}

impl Sampler {
    /// Starts reading the working set of `pid` every five seconds.
    fn start(pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let readings = Arc::new(Mutex::new(Vec::new()));
        let handle = {
            let stop = Arc::clone(&stop);
            let readings = Arc::clone(&readings);
            thread::spawn(move || {
                let started = Instant::now();
                let mut sampler = WorkingSetSampler::new(pid);
                while !stop.load(Ordering::Relaxed) {
                    if let Some(reading) = sampler.sample() {
                        push(&readings, started.elapsed(), reading);
                    }
                    // The sleep is cut into short steps, so a stop is heard at
                    // once and the run does not wait for the next reading.
                    let step = Duration::from_millis(200);
                    let steps = u32::try_from(WORKING_SET_INTERVAL.as_millis() / step.as_millis())
                        .unwrap_or(1)
                        .max(1);
                    for _ in 0..steps {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(step);
                    }
                }
                // One last reading, so the end of the run is in the file.
                if let Some(reading) = sampler.sample() {
                    push(&readings, started.elapsed(), reading);
                }
            })
        };
        Self {
            stop,
            readings,
            handle: Some(handle),
        }
    }

    /// The last reading taken so far, in MB.
    fn last_reading(&self) -> Option<f64> {
        self.readings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .map(|(_, value)| *value)
    }

    /// Stops the readings and hands over everything that was taken.
    fn stop(mut self) -> Vec<(Duration, f64)> {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        self.readings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Adds one reading to the list.
fn push(readings: &Mutex<Vec<(Duration, f64)>>, at: Duration, value: f64) {
    readings
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((at, value));
}

/// The reading at or after every minute the run reached.
fn checkpoints(readings: &[(Duration, f64)]) -> BTreeMap<u64, f64> {
    let mut found = BTreeMap::new();
    for minute in CHECKPOINT_MINUTES {
        if let Some(reading) = checkpoint_at(readings, minute) {
            found.insert(minute, reading);
        }
    }
    found
}

/// The first reading at or after `minute`, when the run reached it.
fn checkpoint_at(readings: &[(Duration, f64)], minute: u64) -> Option<f64> {
    let wanted = Duration::from_secs(minute.saturating_mul(60));
    readings
        .iter()
        .find(|(at, _)| *at >= wanted)
        .map(|(_, value)| *value)
}

/// The number a metric holds.
fn metric_number(result: &BenchResult, name: &str) -> Option<f64> {
    match result.metrics.get(name) {
        Some(Metric::Number(value)) => Some(*value),
        _ => None,
    }
}

/// The scripted turns, one per line, without the empty ones.
pub(crate) fn read_turns(path: &Path) -> Result<Vec<String>, SoakError> {
    let text = std::fs::read_to_string(path).map_err(|source| SoakError::Io {
        path: path.to_owned(),
        source,
    })?;
    let turns: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if turns.is_empty() {
        return Err(SoakError::EmptyFixture {
            path: path.to_owned(),
        });
    }
    // A line the server refuses would cost a turn of the run.
    for line in &turns {
        if line.chars().count() > MAX_TURN_CHARS {
            return Err(SoakError::TooLong {
                what: format!("line of the turns file {}", path.display()),
                limit: MAX_TURN_CHARS,
            });
        }
    }
    Ok(turns)
}

/// Writes the soak's own `.env`: the four provider settings of the stub.
///
/// The owner's `.env` is never read, printed or copied.
pub(crate) fn write_env(path: &Path, env: &[(String, String)]) -> Result<(), SoakError> {
    let mut text = String::new();
    for (name, value) in env {
        text.push_str(name);
        text.push('=');
        text.push_str(value);
        text.push('\n');
    }
    std::fs::write(path, text).map_err(|source| SoakError::Io {
        path: path.to_owned(),
        source,
    })
}

/// The version the server prints, or `unknown` when it prints none.
pub(crate) fn server_version(bin: &Path) -> String {
    let Ok(output) = Command::new(bin).arg("--version").output() else {
        return "unknown".to_owned();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace()
        .last()
        .map(str::to_owned)
        .filter(|token| !token.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// A port that is free right now: the server may walk to the next one, so
/// this is only the first try.
pub(crate) fn free_port() -> Result<u16, SoakError> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

/// The port the server says it bound.
pub(crate) fn port_in_line(line: &str) -> Option<u16> {
    let address = line.trim().strip_prefix(ADDRESS_LINE)?;
    address
        .trim()
        .trim_end_matches('/')
        .rsplit(':')
        .next()?
        .parse()
        .ok()
}

/// Starts the server the soak drives.
///
/// The binary is named, not the options of the soak, so another suite can
/// drive a server of its own with the same helper.
pub(crate) fn start_server(
    server_bin: &Path,
    run_dir: &Path,
    data_dir: &Path,
    repo: &Path,
    env: &[(String, String)],
) -> Result<ServerProcess, SoakError> {
    // The child works in its own folder, so a relative path to the server
    // would be looked up there. It is made absolute first.
    let binary = if server_bin.is_absolute() {
        server_bin.to_owned()
    } else {
        repo.join(server_bin)
    };
    let mut command = Command::new(&binary);
    command
        .arg("--port")
        .arg(free_port()?.to_string())
        .arg("--no-open")
        .arg("--data-dir")
        .arg(data_dir)
        .arg("--curriculum-dir")
        .arg(repo.join("curriculum").join("examples"))
        .arg("--models-manifest")
        .arg(repo.join("models").join("manifest.toml"))
        .current_dir(run_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // The soak's own provider settings win. The process environment beats the
    // `.env` file, so an inherited value of the owner must not reach the
    // server at all.
    for (name, value) in env {
        command.env(name, value);
    }
    for (name, _) in std::env::vars() {
        if name.starts_with("TUTOR_") && !env.iter().any(|(key, _)| key == &name) {
            command.env_remove(name);
        }
    }

    let mut child = command.spawn().map_err(|source| SoakError::Io {
        path: binary,
        source,
    })?;

    // Both streams are read to the end, or the server would block on a full
    // pipe half way through a long run.
    let (sender, lines) = mpsc::channel::<String>();
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| SoakError::Server("the server has no output stream".to_owned()))?;
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let stderr = Arc::new(Mutex::new(Vec::new()));
    let error_stream = child
        .stderr
        .take()
        .ok_or_else(|| SoakError::Server("the server has no error stream".to_owned()))?;
    {
        let sink = Arc::clone(&stderr);
        thread::spawn(move || {
            for line in BufReader::new(error_stream).lines().map_while(Result::ok) {
                let mut sink = sink.lock().unwrap_or_else(PoisonError::into_inner);
                sink.push(line);
                if sink.len() > 50 {
                    sink.remove(0);
                }
            }
        });
    }

    Ok(ServerProcess {
        child,
        lines,
        stderr,
        port: None,
    })
}

/// Takes the session cookie the way the web UI takes it: from the page.
///
/// The page answers 503 when the web UI was not built, and it still carries
/// the cookie: no web build is needed to run the soak. The answer is the
/// whole `name=value` pair, the way a browser sends it back.
pub(crate) fn session_cookie(port: u16) -> Result<String, SoakError> {
    let response = call(port, "GET", "/", None, None)?;
    let header = response
        .header("set-cookie")
        .ok_or_else(|| SoakError::Server("the page carries no session cookie".to_owned()))?;
    let pair = header.split(';').next().unwrap_or(header).trim();
    if !pair.starts_with("tutor_session=") {
        return Err(SoakError::Server(format!(
            "the session cookie is not the one the server expects: {pair}"
        )));
    }
    Ok(pair.to_owned())
}

/// Starts the text-chat session the soak drives.
pub(crate) fn start_session(port: u16, cookie: &str) -> Result<SessionView, SoakError> {
    // The server cuts a topic it finds too long, and the run would ask about
    // something else than it says it does.
    if SOAK_TOPIC.chars().count() > MAX_TOPIC_CHARS {
        return Err(SoakError::TooLong {
            what: "topic".to_owned(),
            limit: MAX_TOPIC_CHARS,
        });
    }
    let body = json!({
        "kind": "text_chat",
        "topic": { "kind": "typed", "text": SOAK_TOPIC },
    })
    .to_string();
    decode(
        &call(port, "POST", "/api/sessions", Some(&body), Some(cookie))?,
        "POST /api/sessions",
    )
}

/// Brings a session that failed back to life.
pub(crate) fn resume(port: u16, cookie: &str, session_id: i64) -> Result<(), SoakError> {
    decode::<SessionView>(
        &call(
            port,
            "POST",
            &format!("/api/sessions/{session_id}/resume"),
            None,
            Some(cookie),
        )?,
        "POST /api/sessions/{id}/resume",
    )?;
    Ok(())
}

/// Waits until the turn `expected` is over.
///
/// The turn ends when the server has stored the reply: the turn number has
/// moved on and the session is waiting again. A turn that ends without the
/// count of finished turns moving is a turn that failed.
pub(crate) fn wait_for_turn(
    port: u16,
    cookie: &str,
    expected: u64,
    before: u32,
) -> Result<TurnOutcome, SoakError> {
    let deadline = Instant::now() + TURN_TIMEOUT;
    loop {
        let snapshot: Snapshot = decode(
            &call(port, "GET", "/api/state", None, Some(cookie))?,
            "GET /api/state",
        )?;
        let Some(session) = snapshot.active_session else {
            return Err(SoakError::Run("the session is gone".to_owned()));
        };
        if session.life != "active" {
            return Ok(TurnOutcome {
                completed: false,
                reason: Some(format!("the session is {}", session.life)),
                turns_completed: session.turns_completed,
            });
        }
        if session.turn >= expected && session.turn_state.as_deref() == Some("waiting") {
            let completed = session.turns_completed > before;
            return Ok(TurnOutcome {
                completed,
                reason: if completed {
                    None
                } else {
                    Some("the turn did not finish".to_owned())
                },
                turns_completed: session.turns_completed,
            });
        }
        if Instant::now() >= deadline {
            return Ok(TurnOutcome {
                completed: false,
                reason: Some("the turn did not end in time".to_owned()),
                turns_completed: session.turns_completed,
            });
        }
        thread::sleep(POLL);
    }
}

/// One request to the server, with the headers its guard asks for.
pub(crate) fn call(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
    cookie: Option<&str>,
) -> Result<HttpResponse, SoakError> {
    let origin = format!("http://127.0.0.1:{port}");
    let ask = HttpRequest {
        method,
        path,
        body,
        content_type: body.map(|_| "application/json"),
        origin: Some(&origin),
        cookie,
    };
    Ok(request(port, &ask)?)
}

/// Reads the answer of the server, or says what went wrong.
pub(crate) fn decode<T: serde::de::DeserializeOwned>(
    response: &HttpResponse,
    what: &str,
) -> Result<T, SoakError> {
    if !(200..300).contains(&response.status) {
        return Err(SoakError::Api {
            what: what.to_owned(),
            status: response.status,
            body: response.text().chars().take(500).collect(),
        });
    }
    Ok(serde_json::from_str(&response.text())?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Distribution;

    /// The fixture of the soak, as the test sees it.
    fn fixture_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/fixtures/soak/turns.txt")
    }

    /// A machine the guard does not mind.
    fn machine() -> MachineInfo {
        MachineInfo {
            cpu: "Test CPU".to_owned(),
            logical_processors: 8,
            ram_mb: 16_384,
            os: "Test OS".to_owned(),
        }
    }

    /// A measurement of a run that reached every checkpoint.
    fn measurement() -> SoakMeasurement {
        let mut checkpoints = BTreeMap::new();
        checkpoints.insert(10, 100.0);
        checkpoints.insert(30, 105.0);
        checkpoints.insert(120, 108.0);
        SoakMeasurement {
            samples: vec![98.0, 99.0, 100.0, 105.0, 108.0],
            checkpoints,
            turns_completed: 12,
            turn_failures: 1,
            session_minutes: 120.0,
        }
    }

    #[test]
    fn the_result_file_carries_the_pinned_metric_keys() {
        let result = build_result(
            &measurement(),
            machine(),
            "2026-10-20T09-15-00Z",
            Profile::Dev,
            "0.0.0",
        )
        .expect("a valid result");
        let keys: Vec<&str> = result.metrics.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec![
                "rss_at_end_mb",
                "rss_at_minute_10_mb",
                "rss_at_minute_120_mb",
                "rss_at_minute_30_mb",
                "rss_baseline_mb",
                "rss_peak_mb",
                "rss_samples_mb",
                "session_minutes",
                "turn_failures",
                "turns_completed",
                "working_set_growth_percent",
            ]
        );
        assert_eq!(result.suite, "soak");
        assert_eq!(result.state, RunState::Warm);
        assert_eq!(result.fixture_set, "soak-turns@1");
        assert_eq!(result.engine.id, "tutor-server");
        assert_eq!(result.engine.model_sha256, None);
        assert_eq!(result.engine.quantization, None);
        assert_eq!(result.engine.threads, 8);
        assert_eq!(result.samples, 5);
        assert!(matches!(
            result.metrics.get("rss_samples_mb"),
            Some(Metric::Distribution(Distribution::Small { .. }))
        ));
        assert!(result.validate().is_ok());

        // A run that reached no minute carries the eight keys and nothing else.
        let short = SoakMeasurement {
            samples: vec![50.0, 51.0],
            ..SoakMeasurement::default()
        };
        let result = build_result(
            &short,
            machine(),
            "2026-10-20T09-15-00Z",
            Profile::Dev,
            "0.0.0",
        )
        .expect("a valid result");
        let keys: Vec<&str> = result.metrics.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec![
                "rss_at_end_mb",
                "rss_baseline_mb",
                "rss_peak_mb",
                "rss_samples_mb",
                "session_minutes",
                "turn_failures",
                "turns_completed",
                "working_set_growth_percent",
            ]
        );
    }

    #[test]
    fn the_growth_uses_the_minute_ten_reading_as_the_baseline() {
        // A run that reached minute ten measures from the minute-ten reading.
        let result = build_result(
            &measurement(),
            machine(),
            "2026-10-20T09-15-00Z",
            Profile::Dev,
            "0.0.0",
        )
        .expect("a valid result");
        assert_eq!(metric_number(&result, "rss_baseline_mb"), Some(100.0));
        assert_eq!(metric_number(&result, "rss_at_end_mb"), Some(108.0));
        assert_eq!(
            metric_number(&result, "working_set_growth_percent"),
            Some(8.0)
        );
        assert_eq!(metric_number(&result, "rss_at_minute_10_mb"), Some(100.0));

        // A run that never reached minute ten measures from its first reading.
        let short = SoakMeasurement {
            samples: vec![50.0, 51.0, 55.0],
            ..SoakMeasurement::default()
        };
        let result = build_result(
            &short,
            machine(),
            "2026-10-20T09-15-00Z",
            Profile::Dev,
            "0.0.0",
        )
        .expect("a valid result");
        assert_eq!(metric_number(&result, "rss_baseline_mb"), Some(50.0));
        assert_eq!(
            metric_number(&result, "working_set_growth_percent"),
            Some(10.0)
        );
        assert!(!result.metrics.contains_key("rss_at_minute_10_mb"));
    }

    #[test]
    fn the_fixture_lines_fit_the_server_limit() {
        let path = fixture_path();
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("the fixture {} is missing: {error}", path.display()));
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        assert!(!lines.is_empty(), "the fixture holds no line");
        for line in &lines {
            assert!(
                line.chars().count() <= MAX_TURN_CHARS,
                "a line of the fixture is longer than {MAX_TURN_CHARS} characters: {line}"
            );
        }
        assert!(
            SOAK_TOPIC.chars().count() <= MAX_TOPIC_CHARS,
            "the topic is longer than {MAX_TOPIC_CHARS} characters: {SOAK_TOPIC}"
        );
    }
}

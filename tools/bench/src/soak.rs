//! The soak: drive the learning engine for a long time and watch its working set.
//!
//! Everything in the result file is measured. The driver starts the local stub
//! provider, starts the engine (`session_host`, an example of `app-core`) as a
//! child process with its own `.env` and its own data folder, holds a text-chat
//! session open with the scripted turns of the fixture, and reads the working
//! set of that process every five seconds. What it measured is what the file
//! says: the engine without the window of the app around it.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::machine::MachineInfo;
use crate::memory::{WORKING_SET_INTERVAL, WorkingSetSampler, growth_percent};
use crate::profile::Profile;
use crate::result::run_id as result_run_id;
use crate::result::{BenchResult, EngineRecord, Metric, ResultError, RunState};
use crate::stats::summarize;
use crate::stub_provider::{StubError, StubProvider, stub_env};

/// The topic every soak run starts with: one fixed sentence, so two runs ask
/// the same thing. The engine cuts a topic to one line of at most
/// [`MAX_TOPIC_CHARS`] characters.
pub const SOAK_TOPIC: &str = "Everyday conversations for a beginner: one short question at a time.";

/// The longest message the engine accepts in one turn
/// (`crates/app-core/src/session/text.rs`).
const MAX_TURN_CHARS: usize = 2_000;

/// The longest topic the engine accepts (`crates/app-core/src/api/sessions.rs`).
const MAX_TOPIC_CHARS: usize = 80;

/// The minutes the run takes its checkpoint readings at.
const CHECKPOINT_MINUTES: [u64; 3] = [10, 30, 120];

/// The growth NFR-R2 allows, in percent.
const NFR_R2_MAX_GROWTH_PERCENT: f64 = 10.0;

/// The fixture set the soak drives.
const FIXTURE_SET: &str = "soak-turns@1";

/// The engine the soak drives.
const ENGINE_ID: &str = "app-core";

/// How long one turn may take before the soak calls it a failure.
const TURN_TIMEOUT: Duration = Duration::from_secs(120);

/// How often the driver asks the engine for its state while a turn runs.
const POLL: Duration = Duration::from_millis(200);

/// How long the engine may take to open, or to answer one command.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(60);

/// What the `soak` command was asked to do.
#[derive(Debug, Clone)]
pub struct SoakOptions {
    /// How long the session runs, in minutes.
    pub minutes: u64,
    /// Where the result file is written.
    pub out: PathBuf,
    /// The engine to drive.
    pub engine_bin: PathBuf,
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
    #[error("the stub provider could not start: {0}")]
    Stub(#[from] StubError),
    #[error("the engine refused {what}: {reason}")]
    Refused { what: String, reason: String },
    #[error("the answer of the engine is not usable: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the engine does not answer: {0}")]
    Engine(String),
    #[error("the turns file {path} holds no line to send")]
    EmptyFixture { path: PathBuf },
    #[error("the {what} is longer than the {limit} characters the engine accepts")]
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

/// Runs the soak: the engine, the session, the turns, the readings, the file.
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

    let mut engine = EngineProcess::start(&options.engine_bin, &run_dir, &data_dir, &repo, &env)?;
    let sampler = Sampler::start(engine.pid());
    let session = engine.start_session()?;
    println!("soak: session {session} started");

    let session_started = Instant::now();
    let deadline = session_started + Duration::from_secs(options.minutes.saturating_mul(60));

    // The tutor speaks first: that opening turn has to end before the soak
    // may send a turn of its own.
    let opening = engine.wait_for_turn(1, 0)?;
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
        let outcome = engine.turn(session, &line, before)?;
        if outcome.completed {
            completed += 1;
        } else {
            failures += 1;
            println!(
                "soak: a turn did not complete: {}",
                outcome.reason.unwrap_or_default()
            );
            engine.resume(session)?;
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

    // The session ends before the engine does, so the last reading is of an
    // engine that is still there.
    if let Err(error) = engine.stop_session(session) {
        println!("soak: the session was not stopped cleanly: {error}");
    }
    let readings = sampler.stop();
    drop(engine);

    let session_minutes = session_started.elapsed().as_secs_f64() / 60.0;
    let measurement = SoakMeasurement {
        samples: readings.iter().map(|(_, value)| *value).collect(),
        checkpoints: checkpoints(&readings),
        turns_completed: completed,
        turn_failures: failures,
        session_minutes,
    };
    let machine = MachineInfo::detect();
    // The harness and the engine are built from one workspace, with one version.
    let version = env!("CARGO_PKG_VERSION");
    let result = build_result(&measurement, machine, &id, options.profile, version)?;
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

/// The engine the soak drives, over the pipes of a child process.
pub(crate) struct EngineProcess {
    child: Child,
    commands: ChildStdin,
    answers: mpsc::Receiver<String>,
    stderr: Arc<Mutex<Vec<String>>>,
}

impl EngineProcess {
    /// Starts the engine and waits until its data folder is open.
    ///
    /// The binary is named, not the options of the soak, so another suite can
    /// drive an engine of its own.
    pub(crate) fn start(
        engine_bin: &Path,
        run_dir: &Path,
        data_dir: &Path,
        repo: &Path,
        env: &[(String, String)],
    ) -> Result<Self, SoakError> {
        // The child works in its own folder, so a relative path would be looked
        // up there. It is made absolute first.
        let binary = repo.join(engine_bin);
        let mut command = Command::new(&binary);
        command
            .arg(repo.join(data_dir))
            .arg(repo.join("curriculum").join("examples"))
            .arg(repo.join("models").join("manifest.toml"))
            .current_dir(run_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // The run's own provider settings win. The process environment beats the
        // `.env` file, so an inherited value of the owner must not reach the
        // engine at all.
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
        let (Some(commands), Some(stdout), Some(errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(SoakError::Engine("it has no pipes".to_owned()));
        };

        // Both streams are read to the end, or the engine would block on a full
        // pipe half way through a long run.
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&stderr);
        thread::spawn(move || {
            for line in BufReader::new(errors).lines().map_while(Result::ok) {
                let mut sink = sink.lock().unwrap_or_else(PoisonError::into_inner);
                sink.push(line);
                if sink.len() > 50 {
                    sink.remove(0);
                }
            }
        });

        let engine = Self {
            child,
            commands,
            answers,
            stderr,
        };
        engine.answer("to open")?;
        Ok(engine)
    }

    /// The pid of the engine: the process whose working set is measured.
    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Starts the text-chat session of the run and names it.
    pub(crate) fn start_session(&mut self) -> Result<i64, SoakError> {
        // The engine cuts a topic it finds too long, and the run would ask about
        // something else than it says it does.
        if SOAK_TOPIC.chars().count() > MAX_TOPIC_CHARS {
            return Err(SoakError::TooLong {
                what: "topic".to_owned(),
                limit: MAX_TOPIC_CHARS,
            });
        }
        #[derive(Deserialize)]
        struct Started {
            id: i64,
        }
        let answer = self.ask("start", json!({ "do": "start", "topic": SOAK_TOPIC }))?;
        Ok(serde_json::from_value::<Started>(answer)?.id)
    }

    /// Sends one message of the learner and waits until its turn is over.
    /// `before` is how many turns had finished by then.
    pub(crate) fn turn(
        &mut self,
        session: i64,
        text: &str,
        before: u32,
    ) -> Result<TurnOutcome, SoakError> {
        #[derive(Deserialize)]
        struct Accepted {
            turn: u64,
        }
        let answer = self.ask("text", json!({ "do": "text", "id": session, "text": text }))?;
        let accepted: Accepted = serde_json::from_value(answer)?;
        self.wait_for_turn(accepted.turn, before)
    }

    /// Brings a session that failed back to life.
    pub(crate) fn resume(&mut self, session: i64) -> Result<(), SoakError> {
        self.ask("resume", json!({ "do": "resume", "id": session }))?;
        Ok(())
    }

    /// Finishes the session.
    pub(crate) fn stop_session(&mut self, session: i64) -> Result<(), SoakError> {
        self.ask("stop", json!({ "do": "stop", "id": session }))?;
        Ok(())
    }

    /// Waits until the turn `expected` is over.
    ///
    /// The turn ends when the engine has stored the reply: the turn number has
    /// moved on and the session is waiting again. A turn that ends without the
    /// count of finished turns moving is a turn that failed.
    pub(crate) fn wait_for_turn(
        &mut self,
        expected: u64,
        before: u32,
    ) -> Result<TurnOutcome, SoakError> {
        let deadline = Instant::now() + TURN_TIMEOUT;
        loop {
            let snapshot: Snapshot =
                serde_json::from_value(self.ask("state", json!({ "do": "state" }))?)?;
            let Some(session) = snapshot.active_session else {
                return Err(SoakError::Run("the session is gone".to_owned()));
            };
            let failed = |reason: String| TurnOutcome {
                completed: false,
                reason: Some(reason),
                turns_completed: session.turns_completed,
            };
            if session.life != "active" {
                return Ok(failed(format!("the session is {}", session.life)));
            }
            if session.turn >= expected && session.turn_state.as_deref() == Some("waiting") {
                if session.turns_completed <= before {
                    return Ok(failed("the turn did not finish".to_owned()));
                }
                return Ok(TurnOutcome {
                    completed: true,
                    reason: None,
                    turns_completed: session.turns_completed,
                });
            }
            if Instant::now() >= deadline {
                return Ok(failed("the turn did not end in time".to_owned()));
            }
            thread::sleep(POLL);
        }
    }

    /// Sends one command and reads its answer.
    fn ask(&mut self, what: &str, command: Value) -> Result<Value, SoakError> {
        writeln!(self.commands, "{command}")
            .and_then(|()| self.commands.flush())
            .map_err(|error| SoakError::Engine(format!("{error}. {}", self.last_errors())))?;
        self.answer(what)
    }

    fn answer(&self, what: &str) -> Result<Value, SoakError> {
        let line = self
            .answers
            .recv_timeout(ANSWER_TIMEOUT)
            .map_err(|error| SoakError::Engine(format!("{error}. {}", self.last_errors())))?;
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Answer {
            Ok(Value),
            Error(String),
        }
        match serde_json::from_str(&line)? {
            Answer::Ok(value) => Ok(value),
            Answer::Error(reason) => Err(SoakError::Refused {
                what: what.to_owned(),
                reason,
            }),
        }
    }

    /// The last lines the engine wrote to its error stream.
    fn last_errors(&self) -> String {
        let lines = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        lines.join(" | ")
    }
}

/// The engine is stopped however the run ends.
impl Drop for EngineProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The working-set readings of the engine, taken while it runs.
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
    // A line the engine refuses would cost a turn of the run.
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
        assert_eq!(result.engine.id, "app-core");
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
    fn the_fixture_lines_fit_the_engine_limit() {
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

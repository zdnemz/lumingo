//! The voice phase of the end-to-end harness: run the voice loop through the
//! `tutor-cli` seam and read what it measured.
//!
//! The phase runs one child process: `tutor-cli chat` with the fake audio
//! backend, the script of the fixture and the stub provider's four settings.
//! The child writes a JSON-lines result file; this module reads that file and
//! never writes it.
//!
//! Two rules bind the child. Its environment carries the stub's four
//! `TUTOR_LLM_*` settings and nothing else of the owner's `TUTOR_*`
//! variables, and it works in the run's own folder, so the owner's `.env` and
//! `providers.toml` are never opened and the owner's per-user data folder is
//! never touched.
//!
//! A phase that measured no turn, or whose child failed, is an error: there
//! is no measurement to report.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::stub_provider::StubError;
use crate::stub_provider::{StubProvider, stub_env};

/// The outcome of a turn that ended in a reply. Every other outcome is a
/// turn that did not.
const REPLIED: &str = "replied";

/// The time the child may take to start.
const STARTUP_BUDGET: Duration = Duration::from_secs(60);

/// The time one turn may take. The child gives up on a turn after 120 seconds
/// itself, so the phase waits longer than that before it calls the run hung.
const TURN_BUDGET: Duration = Duration::from_secs(130);

/// How often the phase asks the child whether it is done.
const POLL: Duration = Duration::from_millis(100);

/// How much of the child's error stream an error message carries.
const ERROR_TAIL: usize = 1_000;

/// What the voice phase was asked to do.
#[derive(Debug, Clone)]
pub struct VoiceOptions {
    /// The `tutor-cli` binary, built with `--features test-support`.
    pub voice_bin: PathBuf,
    /// The script of turns: one `wav:` line per turn.
    pub script: PathBuf,
    /// How many turns the run makes.
    pub turns: u32,
    /// The run's own folder. It is the child's data directory and its working
    /// directory, so the owner's per-user folder is never touched.
    pub data_dir: PathBuf,
    /// Where the child writes its JSON-lines result file.
    pub out: PathBuf,
}

/// The engine that produced a part of the run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EngineInfo {
    pub id: String,
    pub version: String,
    /// `None` for an engine that loads no model.
    pub model_checksum: Option<String>,
}

/// One turn of the run, with the parts it went through.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TurnMeasurement {
    /// The number of the turn.
    pub turn: u64,
    /// `opening`, `text` or `audio`.
    pub input: String,
    /// `replied`, `fallback`, `stopped`, `provider_unavailable` or
    /// `engine_error`.
    pub outcome: String,
    /// The milliseconds of each part. `None` when the turn did not go through
    /// that part.
    pub endpointing_wait_ms: Option<f64>,
    pub stt_finalise_ms: Option<f64>,
    pub llm_first_sentence_ms: Option<f64>,
    pub tts_first_sentence_ms: Option<f64>,
    pub output_start_ms: Option<f64>,
    /// The sum of the parts that are there.
    pub sum_ms: f64,
    /// Whether all five parts are there.
    pub complete: bool,
}

/// What the voice phase measured.
#[derive(Debug, Clone, Default)]
pub struct VoiceMeasurement {
    /// The audio backend of the run: `fake` for this harness.
    pub backend: String,
    /// The speech recognition engine of the run.
    pub stt: Option<EngineInfo>,
    /// The speech synthesis engine of the run.
    pub tts: Option<EngineInfo>,
    /// A warning that belongs with the numbers, for example that the engines
    /// were fakes.
    pub warning: Option<String>,
    /// How the run ended: `completed`, `provider_unavailable`, `interrupted`
    /// or `failed`.
    pub ended: String,
    /// The turns the run planned.
    pub turns_planned: usize,
    /// The turns that ended.
    pub turns_ended: usize,
    /// Every turn of the run, with its parts. The parts of a turn are the
    /// five the report names: the endpointing wait, the STT finalise, the LLM
    /// first sentence, the TTS first sentence and the end-to-end sum.
    pub turns: Vec<TurnMeasurement>,
    /// The turns that went through all five parts.
    pub complete_turns: usize,
    /// The turns that did not end in a reply.
    pub turn_failures: usize,
    /// The frames the capture path dropped.
    pub frames_dropped: u64,
    /// The messages the inbox dropped.
    pub inbox_dropped: u64,
    /// The utterances the backlog dropped.
    pub utterances_dropped: u64,
    /// The turns the recorder dropped.
    pub recorder_dropped: u64,
}

/// Why the voice phase did not finish.
#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("could not use {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the stub provider could not start: {0}")]
    Stub(#[from] StubError),
    #[error("the result file of the voice phase is not in the expected shape: {0}")]
    Shape(String),
    #[error("the voice phase failed: the voice loop ended with exit code {code}: {errors}")]
    Child { code: i32, errors: String },
    #[error("the voice phase wrote no result file (exit code {code}): {errors}")]
    NoResult { code: i32, errors: String },
    #[error("the voice phase did not finish in {seconds} seconds: {errors}")]
    Timeout { seconds: u64, errors: String },
}

/// The environment of the child.
#[derive(Debug, Clone, Default)]
pub struct ChildEnv {
    /// The settings the child gets.
    pub set: Vec<(String, String)>,
    /// The inherited settings that are taken away.
    pub removed: Vec<String>,
}

/// The command of the voice phase: the binary, then `chat`, then the flags.
///
/// A pure function, so the test can hold it against the contract without
/// running anything.
pub fn voice_argv(options: &VoiceOptions) -> Vec<OsString> {
    vec![
        options.voice_bin.clone().into_os_string(),
        "chat".into(),
        "--backend".into(),
        "fake".into(),
        // The provider of the environment: the saved profiles of a
        // `providers.toml` are never looked at.
        "--provider".into(),
        "env".into(),
        // The learner speaks first, so every turn of the run is a spoken turn
        // with all five parts.
        "--learner-first".into(),
        "--script".into(),
        options.script.clone().into_os_string(),
        "--turns".into(),
        options.turns.to_string().into(),
        "--out".into(),
        options.out.clone().into_os_string(),
        "--data-dir".into(),
        options.data_dir.clone().into_os_string(),
        "--scenario".into(),
        scenario_path().into_os_string(),
    ]
}

/// The environment of the child: the stub's four settings and none of the
/// owner's `TUTOR_*` variables.
///
/// The owner's settings are taken out of the environment rather than
/// overwritten, so a setting of the owner that the stub does not use cannot
/// reach the child.
pub fn child_env(inherited: &[(String, String)], stub: &[(String, String)]) -> ChildEnv {
    let removed = inherited
        .iter()
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("TUTOR_"))
        .filter(|name| !stub.iter().any(|(key, _)| key == *name))
        .cloned()
        .collect();
    ChildEnv {
        set: stub.to_vec(),
        removed,
    }
}

/// Reads the JSON-lines result file of a voice run.
///
/// The file holds one run line, one line per turn and one summary line, in
/// that order (`tools/tutor-cli/src/results.rs` writes it). A file that is
/// not in that shape is refused rather than read half way, and so is a file
/// without a turn line: a run that measured no turn is a failure, not a
/// measurement of zero.
pub fn parse_result(text: &str) -> Result<VoiceMeasurement, VoiceError> {
    let mut measurement = VoiceMeasurement::default();
    let mut has_run = false;
    let mut has_summary = false;
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parsed: Line = serde_json::from_str(line)
            .map_err(|error| VoiceError::Shape(format!("line {}: {error}", number + 1)))?;
        match parsed {
            Line::Run(run) => {
                has_run = true;
                measurement.backend = run.backend;
                measurement.turns_planned = run.turns_planned;
                measurement.stt = run.stt;
                measurement.tts = run.tts;
                measurement.warning = run.warning;
            }
            Line::Turn(turn) => measurement.turns.push(turn),
            Line::Summary(summary) => {
                has_summary = true;
                measurement.ended = summary.ended;
                measurement.turns_ended = summary.turns_ended;
                measurement.frames_dropped = summary.frames_dropped;
                measurement.inbox_dropped = summary.inbox_dropped;
                measurement.utterances_dropped = summary.utterances_dropped;
                measurement.recorder_dropped = summary.recorder_dropped;
            }
        }
    }
    if !has_run {
        return Err(VoiceError::Shape(
            "the result file has no run line".to_owned(),
        ));
    }
    if !has_summary {
        return Err(VoiceError::Shape(
            "the result file has no summary line".to_owned(),
        ));
    }
    // The summary line is written even for a run that recorded no turn, so a
    // file without a turn line says that the run measured nothing.
    if measurement.turns.is_empty() {
        return Err(VoiceError::Shape(
            "the result file has no turn line: the run measured no turn".to_owned(),
        ));
    }
    // The complete turns are the ones with all five parts; the run says the
    // same in its summary.
    measurement.complete_turns = measurement
        .turns
        .iter()
        .filter(|turn| turn.complete)
        .count();
    measurement.turn_failures = measurement
        .turns
        .iter()
        .filter(|turn| turn.outcome != REPLIED)
        .count();
    Ok(measurement)
}

/// The end of the child: a child that failed makes the phase fail, even when
/// it left a result file behind.
///
/// `tutor-cli` ends with `0` only when the run finished; every other code
/// says that it did not.
pub fn check_exit(code: i32, errors: &str) -> Result<(), VoiceError> {
    if code == 0 {
        return Ok(());
    }
    Err(VoiceError::Child {
        code,
        errors: errors.to_owned(),
    })
}

/// Runs the voice phase: the child, the wait, the result file, the numbers.
pub fn run(options: &VoiceOptions) -> Result<VoiceMeasurement, VoiceError> {
    std::fs::create_dir_all(&options.data_dir).map_err(|source| VoiceError::Io {
        path: options.data_dir.clone(),
        source,
    })?;

    // The stub stands in for the provider: no key of the owner is needed, and
    // none is read.
    let stub = StubProvider::start()?;
    let settings = stub_env(stub.port());
    let argv = voice_argv(options);
    let inherited: Vec<(String, String)> = std::env::vars().collect();
    let environment = child_env(&inherited, &settings);

    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        // The child works in the run's own folder, so the `.env` next to it is
        // the run's own and never the owner's.
        .current_dir(&options.data_dir)
        .stdin(Stdio::null())
        // The learner text of the run is printed by the child; the harness
        // does not keep it.
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (name, value) in &environment.set {
        command.env(name, value);
    }
    for name in &environment.removed {
        command.env_remove(name);
    }

    println!(
        "e2e: the voice phase runs {} turns of {}",
        options.turns,
        options.script.display()
    );
    let mut child = command.spawn().map_err(|source| VoiceError::Io {
        path: options.voice_bin.clone(),
        source,
    })?;
    let errors = read_stderr(&mut child);
    let status = wait_for(&mut child, options.turns);
    let errors = tail(&errors.join().unwrap_or_default());
    let status = match status? {
        Some(status) => status,
        None => {
            return Err(VoiceError::Timeout {
                seconds: budget(options.turns).as_secs(),
                errors,
            });
        }
    };
    let code = status.code().unwrap_or(-1);
    // A child that failed is a failure of the phase, whether it left a result
    // file behind or not.
    check_exit(code, &errors)?;

    let text = std::fs::read_to_string(&options.out).map_err(|_| VoiceError::NoResult {
        code,
        errors: errors.clone(),
    })?;
    let measurement = parse_result(&text)?;
    println!(
        "e2e: the voice phase measured {} turns, {} of them complete",
        measurement.turns.len(),
        measurement.complete_turns
    );
    Ok(measurement)
}

/// The scenario the voice loop plays: the example unit `tutor-cli` uses by
/// default.
///
/// The path is fixed when the harness is built, so the child can work in the
/// run's own folder instead of the repository, where the owner's `.env` lies.
fn scenario_path() -> PathBuf {
    let mut repository = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    repository.pop();
    repository.pop();
    repository
        .join("curriculum")
        .join("examples")
        .join("a1-u01.example.json")
}

/// The lines of the result file.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Line {
    Run(RunLine),
    Turn(TurnMeasurement),
    Summary(SummaryLine),
}

/// The run line: what the run was made of.
#[derive(Debug, Deserialize)]
struct RunLine {
    backend: String,
    stt: Option<EngineInfo>,
    tts: Option<EngineInfo>,
    turns_planned: usize,
    warning: Option<String>,
}

/// The summary line: how the run ended and what it dropped.
#[derive(Debug, Deserialize)]
struct SummaryLine {
    ended: String,
    turns_ended: usize,
    frames_dropped: u64,
    inbox_dropped: u64,
    utterances_dropped: u64,
    recorder_dropped: u64,
}

/// Reads the child's error stream to the end, so the child never waits for a
/// full pipe.
fn read_stderr(child: &mut Child) -> JoinHandle<String> {
    let Some(stream) = child.stderr.take() else {
        return std::thread::spawn(String::new);
    };
    std::thread::spawn(move || {
        use std::io::Read;
        let mut text = String::new();
        let mut reader = std::io::BufReader::new(stream);
        let _ = reader.read_to_string(&mut text);
        text
    })
}

/// Waits for the child, up to the time its own turns may take. `None` when the
/// child did not finish in time; it is stopped then.
fn wait_for(child: &mut Child, turns: u32) -> Result<Option<ExitStatus>, VoiceError> {
    let deadline = Instant::now() + budget(turns);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Some(status)),
            Ok(None) => {}
            Err(source) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(VoiceError::Io {
                    path: PathBuf::from("the voice phase"),
                    source,
                });
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(POLL);
    }
}

/// The time the child may take: its startup, then every turn.
fn budget(turns: u32) -> Duration {
    STARTUP_BUDGET + TURN_BUDGET * turns
}

/// The last part of a text, for an error message.
fn tail(text: &str) -> String {
    let count = text.chars().count();
    if count <= ERROR_TAIL {
        return text.to_owned();
    }
    text.chars().skip(count - ERROR_TAIL).collect()
}

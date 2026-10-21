//! The end-to-end harness: the real server, the voice phase, one result file.
//!
//! The run has two phases. The first drives the real `tutor-server` over its
//! own HTTP with a scripted text session, and counts the turns the server ran
//! to the end. The second runs the voice loop through the `tutor-cli` seam
//! with fake speech engines and the loopback stub provider, and reads the
//! latency parts of every turn.
//!
//! What this measures is the harness, over the real server, with fake speech
//! engines. It is not a measurement of NFR-P1: that number needs the owner's
//! own audio, the real speech engines and the owner's provider. The engine
//! record of the result says which engine produced the numbers, so a reader
//! cannot mistake them for a real one.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::json;
use time::OffsetDateTime;

use crate::e2e_voice;
use crate::e2e_voice::{TurnMeasurement, VoiceError, VoiceMeasurement, VoiceOptions};
use crate::http_client::HttpError;
use crate::machine::MachineInfo;
use crate::profile::{GuardError, Profile, check_profile};
use crate::result::run_id as result_run_id;
use crate::result::{BenchResult, EngineRecord, Metric, ResultError, RunState};
use crate::soak::{self, SoakError};
use crate::stats::{Distribution, percentile_sorted};
use crate::stub_provider::{StubProvider, stub_env};

/// The suite the result file names.
const SUITE: &str = "e2e";

/// The questions the server phase asks. The same list for every run, so two
/// runs ask the same thing, and every line is short enough for the server.
const PROMPTS: [&str; 4] = [
    "Hello! How are you today?",
    "Can you tell me about your morning?",
    "What did you do yesterday?",
    "What do you like to eat?",
];

/// What the `e2e` command was asked to do.
#[derive(Debug, Clone)]
pub struct E2eOptions {
    /// The tag the result carries.
    pub profile: Profile,
    /// Where the result file is written.
    pub out: PathBuf,
    /// The server the first phase drives.
    pub server_bin: PathBuf,
    /// The `tutor-cli` the second phase runs, built with `--features
    /// test-support`.
    pub voice_bin: PathBuf,
    /// The script of the voice phase.
    pub script: PathBuf,
    /// How many turns each phase makes.
    pub turns: u32,
    /// Where the run keeps its own folders. `None` means
    /// [`default_work_dir`].
    pub work_dir: Option<PathBuf>,
    /// The fixture set the result names.
    pub fixture_set: String,
}

/// What one end-to-end run measured.
#[derive(Debug, Clone, Default)]
pub struct E2eMeasurement {
    /// What the voice phase measured.
    pub voice: VoiceMeasurement,
    /// The scripted turns the server ran to the end.
    pub server_turns_completed: u64,
    /// The scripted turns the server did not run to the end.
    pub server_turn_failures: u64,
}

/// What the run left behind.
#[derive(Debug, Clone)]
pub struct E2eOutcome {
    /// The result file that was written.
    pub result_path: PathBuf,
    /// What the run measured.
    pub measurement: E2eMeasurement,
}

/// Why an end-to-end run did not finish.
#[derive(Debug, thiserror::Error)]
pub enum E2eError {
    #[error("could not use {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the server phase failed: {0}")]
    Server(#[from] SoakError),
    #[error("the stub provider could not start: {0}")]
    Stub(#[from] HttpError),
    #[error("the voice phase failed: {0}")]
    Voice(#[from] VoiceError),
    #[error("the result is not valid: {0}")]
    Result(#[from] ResultError),
    #[error("this machine may not carry the tag {0}: {1}")]
    Profile(String, GuardError),
}

/// Where an end-to-end run keeps its work directory when the caller names
/// none.
///
/// `/var/tmp` and not `/tmp`, for the reason the soak gives: a session restart
/// can wipe `/tmp`.
pub fn default_work_dir(run_id: &str) -> PathBuf {
    let root = if cfg!(windows) {
        std::env::temp_dir()
    } else {
        PathBuf::from("/var/tmp")
    };
    root.join("lumingo-e2e").join(run_id)
}

/// Builds the result of an end-to-end run: the measured numbers and nothing
/// else.
///
/// The metric keys are pinned: five distributions and nine numbers. The five
/// distribution keys are the names the app records into `perf_samples`, so the
/// harness and the app speak about the same parts.
pub fn build_result(
    measurement: &E2eMeasurement,
    machine: MachineInfo,
    run_id: &str,
    profile: Profile,
    fixture_set: &str,
) -> Result<BenchResult, ResultError> {
    let voice = &measurement.voice;
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "endpoint_ms".to_owned(),
        distribution(
            "endpoint_ms",
            parts(&voice.turns, |turn| turn.endpointing_wait_ms),
        )?,
    );
    metrics.insert(
        "stt_ms".to_owned(),
        distribution("stt_ms", parts(&voice.turns, |turn| turn.stt_finalise_ms))?,
    );
    metrics.insert(
        "llm_first_sentence_ms".to_owned(),
        distribution(
            "llm_first_sentence_ms",
            parts(&voice.turns, |turn| turn.llm_first_sentence_ms),
        )?,
    );
    metrics.insert(
        "tts_first_ms".to_owned(),
        distribution(
            "tts_first_ms",
            parts(&voice.turns, |turn| turn.tts_first_sentence_ms),
        )?,
    );
    // The end-to-end figure is the sum of a turn, and it counts the turns that
    // went through all five parts: a turn that went through fewer is measured
    // by its own parts, not by a sum that would leave a hole in it.
    metrics.insert(
        "e2e_ms".to_owned(),
        distribution(
            "e2e_ms",
            voice
                .turns
                .iter()
                .filter(|turn| turn.complete)
                .map(|turn| turn.sum_ms)
                .collect(),
        )?,
    );
    metrics.insert("turns".to_owned(), Metric::Number(voice.turns.len() as f64));
    metrics.insert(
        "complete_turns".to_owned(),
        Metric::Number(voice.complete_turns as f64),
    );
    metrics.insert(
        "turn_failures".to_owned(),
        Metric::Number(voice.turn_failures as f64),
    );
    metrics.insert(
        "frames_dropped".to_owned(),
        Metric::Number(voice.frames_dropped as f64),
    );
    metrics.insert(
        "inbox_dropped".to_owned(),
        Metric::Number(voice.inbox_dropped as f64),
    );
    metrics.insert(
        "utterances_dropped".to_owned(),
        Metric::Number(voice.utterances_dropped as f64),
    );
    metrics.insert(
        "recorder_dropped".to_owned(),
        Metric::Number(voice.recorder_dropped as f64),
    );
    metrics.insert(
        "server_turns_completed".to_owned(),
        Metric::Number(measurement.server_turns_completed as f64),
    );
    metrics.insert(
        "server_turn_failures".to_owned(),
        Metric::Number(measurement.server_turn_failures as f64),
    );

    let threads = machine.logical_processors;
    Ok(BenchResult {
        suite: SUITE.to_owned(),
        run_id: run_id.to_owned(),
        profile,
        machine,
        engine: engine_record(voice, threads)?,
        state: RunState::Warm,
        fixture_set: fixture_set.to_owned(),
        samples: voice.turns.len(),
        metrics,
    })
}

/// Runs the end-to-end harness: the server phase, the voice phase, the file.
pub fn run(options: &E2eOptions) -> Result<E2eOutcome, E2eError> {
    let machine = MachineInfo::detect();
    // A `floor` tag on an uncapped machine is refused before anything is run.
    if let Err(error) = check_profile(options.profile, &machine) {
        return Err(E2eError::Profile(
            options.profile.as_str().to_owned(),
            error,
        ));
    }

    let id = result_run_id(OffsetDateTime::now_utc());
    let work_dir = options
        .work_dir
        .clone()
        .unwrap_or_else(|| default_work_dir(&id));
    std::fs::create_dir_all(&work_dir).map_err(|source| E2eError::Io {
        path: work_dir.clone(),
        source,
    })?;
    println!("e2e: work directory {}", work_dir.display());

    let server = drive_server(options, &work_dir)?;
    let voice = drive_voice(options, &work_dir)?;

    let measurement = E2eMeasurement {
        voice,
        server_turns_completed: server.completed,
        server_turn_failures: server.failures,
    };
    let threads = machine.logical_processors;
    let result = build_result(
        &measurement,
        machine,
        &id,
        options.profile,
        &options.fixture_set,
    )?;
    let path = result.write_to(&options.out)?;
    println!("e2e: wrote {}", path.display());
    println!(
        "e2e: the engine was {} {} on {} threads: these numbers say how the harness behaves, \
         not how real speech behaves",
        result.engine.id, result.engine.version, threads
    );
    Ok(E2eOutcome {
        result_path: path,
        measurement,
    })
}

/// What the server phase counted.
#[derive(Debug, Clone, Copy, Default)]
struct ServerPhase {
    /// The scripted turns the server ran to the end.
    completed: u64,
    /// The scripted turns the server did not run to the end.
    failures: u64,
}

/// The first phase: the real server, its own folders, a scripted session.
///
/// The server gets its own `.env` and its own data folder inside the run's
/// work directory, so the owner's per-user folder, `.env` and `providers.toml`
/// are never touched.
fn drive_server(options: &E2eOptions, work_dir: &Path) -> Result<ServerPhase, E2eError> {
    let run_dir = work_dir.join("server");
    let data_dir = work_dir.join("data");
    std::fs::create_dir_all(&run_dir).map_err(|source| E2eError::Io {
        path: run_dir.clone(),
        source,
    })?;
    std::fs::create_dir_all(&data_dir).map_err(|source| E2eError::Io {
        path: data_dir.clone(),
        source,
    })?;

    // The stub stands in for the provider: no key of the owner is needed, and
    // none is read.
    let stub = StubProvider::start()?;
    let env = stub_env(stub.port());
    soak::write_env(&run_dir.join(".env"), &env)?;
    println!("e2e: the stub provider is on {}", stub.base_url());

    let mut server = soak::start_server(
        &options.server_bin,
        &run_dir,
        &data_dir,
        &repository_root(),
        &env,
    )?;
    let port = server.port()?;
    let cookie = soak::session_cookie(port)?;
    let session = soak::start_session(port, &cookie)?;
    println!(
        "e2e: the server is running on port {port}, session {}",
        session.id
    );

    // The tutor speaks first: that opening turn has to end before the session
    // may take a turn of its own. It is a precondition of the scripted turns,
    // not one of them.
    let opening = soak::wait_for_turn(port, &cookie, 1, 0)?;
    if !opening.completed {
        return Err(E2eError::Server(SoakError::Run(format!(
            "the opening turn did not complete: {}",
            opening.reason.unwrap_or_default()
        ))));
    }

    let mut phase = ServerPhase::default();
    let mut before = opening.turns_completed;
    for index in 0..options.turns {
        let prompt = PROMPTS[index as usize % PROMPTS.len()];
        let body = json!({ "text": prompt }).to_string();
        let accepted: soak::TurnAccepted = soak::decode(
            &soak::call(
                port,
                "POST",
                &format!("/api/sessions/{}/text", session.id),
                Some(&body),
                Some(&cookie),
            )?,
            "POST /api/sessions/{id}/text",
        )?;
        let outcome = soak::wait_for_turn(port, &cookie, accepted.turn, before)?;
        if outcome.completed {
            phase.completed += 1;
        } else {
            phase.failures += 1;
            println!(
                "e2e: a turn did not complete: {}",
                outcome.reason.unwrap_or_default()
            );
            soak::resume(port, &cookie, session.id)?;
        }
        before = outcome.turns_completed;
    }

    // The session ends before the server does, so the server is still there
    // when the result file is written.
    let stop_body = json!({ "cancel": false }).to_string();
    if let Err(error) = soak::call(
        port,
        "POST",
        &format!("/api/sessions/{}/stop", session.id),
        Some(&stop_body),
        Some(&cookie),
    ) {
        println!("e2e: the session was not stopped cleanly: {error}");
    }
    server.stop();
    println!(
        "e2e: the server phase ran {} turns, {} of them complete",
        phase.completed + phase.failures,
        phase.completed
    );
    Ok(phase)
}

/// The second phase: the voice loop, with fake engines and the stub provider.
///
/// The phase refuses a run that measured no turn, so the measurement it hands
/// over always holds at least one turn.
fn drive_voice(options: &E2eOptions, work_dir: &Path) -> Result<VoiceMeasurement, E2eError> {
    let data_dir = work_dir.join("voice");
    let repo = repository_root();
    let voice = VoiceOptions {
        // The child works in the run's own folder, so a relative path would be
        // looked up there instead of in the repository.
        voice_bin: absolute(&options.voice_bin, &repo),
        script: absolute(&options.script, &repo),
        turns: options.turns,
        data_dir: data_dir.clone(),
        out: data_dir.join("result.jsonl"),
    };
    let measurement = e2e_voice::run(&voice)?;
    if let Some(warning) = &measurement.warning {
        println!("e2e: the voice phase says: {warning}");
    }
    Ok(measurement)
}

/// A path of the run, made absolute against the repository.
fn absolute(path: &Path, repo: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_owned()
    } else {
        repo.join(path)
    }
}

/// The root of the repository the harness was built in.
///
/// It is fixed when the harness is built, so the run finds the curriculum and
/// the models whatever folder it is started from.
fn repository_root() -> PathBuf {
    let mut repository = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    repository.pop();
    repository.pop();
    repository
}

/// The engine the numbers came from: the speech engine the voice phase
/// reported.
///
/// The recognition engine comes first, because it is the one that turns the
/// learner's voice into text. A run with no engine at all is a failure: there
/// is nothing to name.
fn engine_record(voice: &VoiceMeasurement, threads: u32) -> Result<EngineRecord, ResultError> {
    let engine = voice.stt.as_ref().or(voice.tts.as_ref()).ok_or_else(|| {
        ResultError::Invalid("the voice phase reported no speech engine".to_owned())
    })?;
    Ok(EngineRecord {
        id: engine.id.clone(),
        version: engine.version.clone(),
        model_sha256: engine.model_checksum.clone(),
        quantization: None,
        threads,
    })
}

/// The values of one part over the turns that went through it.
fn parts(turns: &[TurnMeasurement], part: fn(&TurnMeasurement) -> Option<f64>) -> Vec<f64> {
    turns.iter().filter_map(part).collect()
}

/// The summary of one series of timings.
///
/// The percentiles are always there, because the report reads `p50` and `p95`
/// and the plan's gate looks for them. The count beside them says how many
/// samples they rest on, so a reader of a short run sees that three samples
/// are three samples.
///
/// A series with no value is a failure: a result file may not carry an empty
/// distribution, and a run that measured nothing is not a measurement of zero.
fn distribution(name: &str, values: Vec<f64>) -> Result<Metric, ResultError> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return Err(ResultError::Invalid(format!("the run measured no {name}")));
    }
    let mut sorted = values;
    sorted.sort_by(f64::total_cmp);
    let count = sorted.len();
    let min = sorted.first().copied().unwrap_or_default();
    let max = sorted.last().copied().unwrap_or_default();
    Ok(Metric::Distribution(Distribution::Percentiles {
        count,
        min,
        p50: percentile_sorted(&sorted, 50.0).unwrap_or(min),
        p95: percentile_sorted(&sorted, 95.0).unwrap_or(max),
        p99: percentile_sorted(&sorted, 99.0).unwrap_or(max),
        max,
    }))
}

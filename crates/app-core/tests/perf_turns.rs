#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

//! FR-V8 in production: a voice session that is measured stores what was
//! measured, and the diagnostics reader gives it back under the five names.
//!
//! The session runs over the session manager with the fakes, so the wiring in
//! `session::voice` is what is exercised: the loop's latency report becomes a
//! row per measured part.

mod common;

use std::fmt;
use std::sync::{Mutex, Once};
use std::time::Duration;

use app_core::api::{
    ServerEvent, SessionKind, StartSessionRequest, StopRequest, TopicChoice, TurnPhase,
};
use app_core::voice::testing::{ReplyScript, Step};
use app_core::{AppCore, hardware};
use common::sessions::{SessionRig, Setup, request, rig};
use storage::{PerfSample, Timestamp};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// The names the diagnostics reader reads back, in the order it reads them.
/// The first four are the parts of a turn; the last is the whole turn.
const METRICS: [&str; 5] = [
    "endpoint_ms",
    "stt_ms",
    "llm_first_sentence_ms",
    "tts_first_ms",
    "e2e_ms",
];

fn reply(text: &str) -> Step {
    Step::Reply(ReplyScript::new(&[text]))
}

fn conversation(topic: &str) -> StartSessionRequest {
    StartSessionRequest {
        topic: Some(TopicChoice::Typed {
            text: topic.to_owned(),
        }),
        ..request(SessionKind::Conversation)
    }
}

fn is_listening(events: &[ServerEvent], after: usize) -> bool {
    events.iter().skip(after).any(|e| {
        matches!(
            e,
            ServerEvent::TurnState {
                state: TurnPhase::Listening,
                ..
            }
        )
    })
}

/// One utterance: a tone for 800 ms, then silence until the end is heard.
async fn speak_one_utterance(r: &SessionRig) {
    let backend = r.audio.as_ref().unwrap().backend.inner.clone();
    backend.set_input_tone(Some(440.0));
    tokio::time::sleep(Duration::from_millis(800)).await;
    backend.set_input_tone(None);
}

/// What the event stream said about a turn.
#[derive(Clone, Copy)]
struct Measured {
    turn: u64,
    /// The four parts that have a row of their own.
    parts: [Option<f64>; 4],
    sum_ms: f64,
    complete: bool,
}

fn measured(events: &[ServerEvent]) -> Option<Measured> {
    events.iter().find_map(|e| match e {
        ServerEvent::LatencyReport {
            turn,
            endpointing_wait_ms,
            stt_finalise_ms,
            llm_first_sentence_ms,
            tts_first_sentence_ms,
            sum_ms,
            complete,
            ..
        } => Some(Measured {
            turn: *turn,
            parts: [
                *endpointing_wait_ms,
                *stt_finalise_ms,
                *llm_first_sentence_ms,
                *tts_first_sentence_ms,
            ],
            sum_ms: *sum_ms,
            complete: *complete,
        }),
        _ => None,
    })
}

/// Every latency report of the stream, in the order it was published.
fn measured_turns(events: &[ServerEvent]) -> Vec<Measured> {
    events
        .iter()
        .filter_map(|e| match e {
            ServerEvent::LatencyReport { .. } => measured(std::slice::from_ref(e)),
            _ => None,
        })
        .collect()
}

/// The rows the turn must have written: one per part it went through, plus the
/// end-to-end row of a complete turn.
fn expected_rows(measured: &Measured) -> Vec<(&'static str, f64)> {
    let mut rows: Vec<(&'static str, f64)> = METRICS[..4]
        .iter()
        .zip(measured.parts)
        .filter_map(|(metric, value)| value.map(|value| (*metric, value)))
        .collect();
    if measured.complete {
        rows.push(("e2e_ms", measured.sum_ms));
    }
    rows
}

/// Every row of the five metrics, oldest first.
async fn rows(core: &AppCore) -> Vec<PerfSample> {
    let since = Timestamp::parse("2020-01-01T00:00:00.000Z").expect("a timestamp");
    let db = core.database().diagnostics();
    let mut all = Vec::new();
    for metric in METRICS {
        all.extend(db.perf_samples(metric, &since).await.expect("the samples"));
    }
    all.sort_by_key(|row| row.id);
    all
}

/// The rows of one turn, once they have all arrived.
async fn wait_for_rows(core: &AppCore, turn: u64, expected: usize) -> Vec<PerfSample> {
    let wanted = Some(i64::try_from(turn).expect("the turn number"));
    for _ in 0..2_000 {
        let rows: Vec<PerfSample> = rows(core)
            .await
            .into_iter()
            .filter(|row| row.turn_seq == wanted)
            .collect();
        if rows.len() >= expected {
            return rows;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the rows of turn {turn} did not arrive");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_measured_turn_records_its_parts_and_the_reader_gives_them_back() {
    let r = rig(Setup {
        steps: vec![
            reply("Hello! What is your name?"),
            reply("Nice to meet you, Dewi."),
        ],
        speech: Some(vec!["my name is Dewi"]),
        ..Setup::default()
    })
    .await;
    let view = r.start(conversation("introductions")).await;
    // The tag the startup measurement gave this machine. The core keeps its
    // own copy private, so it is read the way the diagnostics page reads it.
    let tag = hardware::profile_tag(&r.core().diagnostics().await.expect("the report").hardware);

    r.events
        .wait("the opening", |events| is_listening(events, 1))
        .await;
    let mark = r.mark().await;
    speak_one_utterance(&r).await;

    // The learner is told the measurement.
    r.events.wait_for("LatencyReport", mark).await;
    let reports = measured_turns(&r.events.all());
    assert!(
        reports.len() >= 2,
        "the opening and the turn that was spoken"
    );
    // The turn the learner spoke is the one that went through the microphone.
    let spoken = reports
        .iter()
        .find(|report| report.parts[0].is_some())
        .expect("the turn that was spoken");
    assert!(
        spoken.complete,
        "a spoken turn that was answered by speech is complete"
    );

    // Every measured turn recorded its own parts.
    for report in &reports {
        let expected = expected_rows(report);
        assert!(!expected.is_empty(), "turn {} was measured", report.turn);
        let rows = wait_for_rows(r.core(), report.turn, expected.len()).await;
        assert_eq!(
            rows.len(),
            expected.len(),
            "turn {}: one row per measured part, and nothing else",
            report.turn
        );
        for (metric, value) in &expected {
            let row = rows
                .iter()
                .find(|row| row.metric == *metric)
                .unwrap_or_else(|| panic!("the row for {metric}"));
            assert!(
                (row.value_ms - value).abs() < 1e-9,
                "{metric}: {} instead of {value}",
                row.value_ms
            );
            assert_eq!(row.session_id, Some(view.id));
            assert_eq!(
                row.turn_seq,
                Some(i64::try_from(report.turn).expect("the turn number"))
            );
            assert_eq!(row.profile_tag, tag);
        }
    }

    // `output_start` is inside the end-to-end number, not a row of its own.
    let since = Timestamp::parse("2020-01-01T00:00:00.000Z").expect("a timestamp");
    let output_rows = r
        .core()
        .database()
        .diagnostics()
        .perf_samples("output_start_ms", &since)
        .await
        .expect("the samples");
    assert!(
        output_rows.is_empty(),
        "the output part has no row of its own"
    );

    // The reader gives the same numbers back under the five names.
    let all = rows(r.core()).await;
    let report = r.core().diagnostics().await.expect("the report");
    let names: Vec<&str> = report
        .latency
        .iter()
        .map(|stat| stat.metric.as_str())
        .collect();
    assert_eq!(names, METRICS);
    for stat in &report.latency {
        let samples = all.iter().filter(|row| row.metric == stat.metric).count();
        assert_eq!(
            usize::try_from(stat.stats.count).expect("the count"),
            samples,
            "{}: the reader counted the rows",
            stat.metric
        );
    }
    // The end-to-end number is there, because the turn was complete.
    let e2e = report
        .latency
        .iter()
        .find(|stat| stat.metric == "e2e_ms")
        .expect("the metric");
    assert_eq!(e2e.stats.count, 1, "one complete turn");
    let median = e2e.stats.p50_ms.expect("the median");
    assert!((median - spoken.sum_ms).abs() < 1e-9, "{median}");
}

// ---- the log of the program ----------------------------------------------------

/// Every event the program logged, with its level and its fields.
static LOG: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

/// Starts collecting the log of the program. Once per process: the subscriber
/// is global, so it sees the tasks of every test.
static CAPTURE: Once = Once::new();

fn capture_logs() {
    CAPTURE.call_once(|| {
        let _ = tracing::subscriber::set_global_default(Capture);
    });
}

fn log() -> Vec<(Level, String)> {
    LOG.lock().expect("the log").clone()
}

/// A subscriber that keeps what the program logged.
struct Capture;

impl Subscriber for Capture {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let level = *event.metadata().level();
        LOG.lock().expect("the log").push((level, fields.0));
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

/// The fields of one event, as text.
#[derive(Default)]
struct Fields(String);

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.push_str(&format!(" {}={:?}", field.name(), value));
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.push_str(&format!(" {}={value}", field.name()));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.push_str(&format!(" {}={value}", field.name()));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_that_fails_is_a_warning_and_the_turn_still_ends() {
    capture_logs();
    let r = rig(Setup {
        steps: vec![
            reply("Hello! What is your name?"),
            reply("Nice to meet you, Dewi."),
        ],
        speech: Some(vec!["my name is Dewi"]),
        ..Setup::default()
    })
    .await;
    let view = r.start(conversation("introductions")).await;
    r.events
        .wait("the opening", |events| is_listening(events, 1))
        .await;

    // The database goes away, so the measurement cannot be stored.
    r.core()
        .database()
        .close()
        .await
        .expect("close the database");

    let mark = r.mark().await;
    speak_one_utterance(&r).await;

    // The learner is told the measurement all the same ...
    let events = r.events.wait_for("LatencyReport", mark).await;
    let measured = measured(&events[mark..]).expect("the latency report of the turn");
    // ... and the turn ends all the same.
    r.events
        .wait("the turn to end", |events| is_listening(events, mark))
        .await;

    // The failure is a warning, and it says nothing about what was said.
    let (level, line) = log()
        .into_iter()
        .find(|(_, line)| line.contains("the turn's latency could not be recorded"))
        .expect("the warning about the failed write");
    assert_eq!(level, Level::WARN, "{line}");
    assert!(line.contains(&format!("turn={}", measured.turn)), "{line}");
    // The tag belongs to the machine, not to a constant: the core's own
    // snapshot carries the hardware it measured, and the tag follows it.
    assert!(
        line.contains(&format!(
            "profile_tag={}",
            hardware::profile_tag(&r.core().snapshot().hardware)
        )),
        "{line}"
    );
    assert!(!line.contains("my name is Dewi"), "{line}");

    // The session can still be stopped: a failed measurement breaks nothing.
    r.core()
        .stop_session(view.id, StopRequest { cancel: true })
        .await
        .expect("the session ends");
}

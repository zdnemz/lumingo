#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

//! The end-to-end command: the result file it writes and the run it refuses.
//!
//! Nothing here starts a process: the run needs a `session_host` and a
//! `tutor-cli` that are built with `--features test-support`, so the result
//! and the failures are checked on their own.

use std::path::PathBuf;

use bench::e2e::{E2eMeasurement, build_result, default_work_dir};
use bench::e2e_voice::{EngineInfo, TurnMeasurement, VoiceMeasurement};
use bench::machine::MachineInfo;
use bench::profile::Profile;
use bench::result::{BenchResult, Metric, RunState};
use bench::stats::Distribution;

/// The keys a metric carries in the written file.
fn keys_of(result: &BenchResult, name: &str) -> Vec<String> {
    let value = serde_json::to_value(&result.metrics[name]).expect("a metric");
    let object = value.as_object().expect("a metric is an object");
    let mut keys: Vec<String> = object.keys().cloned().collect();
    keys.sort();
    keys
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

/// A turn that went through all five parts.
fn complete_turn(turn: u64) -> TurnMeasurement {
    TurnMeasurement {
        turn,
        input: "audio".to_owned(),
        outcome: "replied".to_owned(),
        endpointing_wait_ms: Some(608.0),
        stt_finalise_ms: Some(700.0),
        llm_first_sentence_ms: Some(900.0),
        tts_first_sentence_ms: Some(300.0),
        output_start_ms: Some(50.0),
        sum_ms: 2558.0,
        complete: true,
    }
}

/// A turn that went through no part at all.
fn empty_turn(turn: u64) -> TurnMeasurement {
    TurnMeasurement {
        turn,
        input: "audio".to_owned(),
        outcome: "provider_unavailable".to_owned(),
        endpointing_wait_ms: None,
        stt_finalise_ms: None,
        llm_first_sentence_ms: None,
        tts_first_sentence_ms: None,
        output_start_ms: None,
        sum_ms: 0.0,
        complete: false,
    }
}

/// A measurement of a run that measured two turns.
fn measurement() -> E2eMeasurement {
    E2eMeasurement {
        voice: VoiceMeasurement {
            backend: "fake".to_owned(),
            stt: Some(EngineInfo {
                id: "fake-stt".to_owned(),
                version: "test".to_owned(),
                model_checksum: None,
            }),
            tts: Some(EngineInfo {
                id: "fake-tts".to_owned(),
                version: "test".to_owned(),
                model_checksum: None,
            }),
            warning: Some("fake devices and fake speech engines".to_owned()),
            ended: "completed".to_owned(),
            turns_planned: 2,
            turns_ended: 2,
            turns: vec![complete_turn(1), empty_turn(2)],
            complete_turns: 1,
            turn_failures: 1,
            frames_dropped: 3,
            inbox_dropped: 0,
            utterances_dropped: 1,
            recorder_dropped: 0,
        },
        server_turns_completed: 3,
        server_turn_failures: 0,
    }
}

#[test]
fn the_result_file_carries_the_pinned_metric_keys() {
    let result = build_result(
        &measurement(),
        machine(),
        "2026-10-21T09-15-00Z",
        Profile::Dev,
        "e2e-tone@1",
    )
    .expect("a valid result");

    let keys: Vec<&str> = result.metrics.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec![
            "complete_turns",
            "e2e_ms",
            "endpoint_ms",
            "frames_dropped",
            "inbox_dropped",
            "llm_first_sentence_ms",
            "recorder_dropped",
            "server_turn_failures",
            "server_turns_completed",
            "stt_ms",
            "tts_first_ms",
            "turn_failures",
            "turns",
            "utterances_dropped",
        ]
    );

    // The file names the suite, the state and the fixture set.
    assert_eq!(result.suite, "e2e");
    assert_eq!(result.state, RunState::Warm);
    assert_eq!(result.fixture_set, "e2e-tone@1");
    assert_eq!(result.profile, Profile::Dev);
    assert_eq!(result.samples, 2);
    assert_eq!(result.file_name(), "e2e-dev-warm-2026-10-21T09-15-00Z.json");

    // The engine is the one the voice phase reported.
    assert_eq!(result.engine.id, "fake-stt");
    assert_eq!(result.engine.version, "test");
    assert_eq!(result.engine.model_sha256, None);
    assert_eq!(result.engine.quantization, None);
    assert_eq!(result.engine.threads, 8);

    // The numbers.
    let number = |name: &str| -> f64 {
        match result.metrics.get(name) {
            Some(Metric::Number(value)) => *value,
            other => panic!("{name} is not a number: {other:?}"),
        }
    };
    assert_eq!(number("turns"), 2.0);
    assert_eq!(number("complete_turns"), 1.0);
    assert_eq!(number("turn_failures"), 1.0);
    assert_eq!(number("frames_dropped"), 3.0);
    assert_eq!(number("inbox_dropped"), 0.0);
    assert_eq!(number("utterances_dropped"), 1.0);
    assert_eq!(number("recorder_dropped"), 0.0);
    assert_eq!(number("server_turns_completed"), 3.0);
    assert_eq!(number("server_turn_failures"), 0.0);

    // The five distributions are the names the app records into
    // `perf_samples`. Two turns are too few for a tail percentile, so the
    // repository's own rule gives them the small shape: the count, the
    // minimum, the median and the maximum, and no percentile.
    for name in [
        "endpoint_ms",
        "stt_ms",
        "llm_first_sentence_ms",
        "tts_first_ms",
        "e2e_ms",
    ] {
        match result.metrics.get(name) {
            Some(Metric::Distribution(Distribution::Small {
                count,
                min,
                median,
                max,
            })) => {
                assert_eq!(*count, 1);
                assert!(min.is_finite() && median.is_finite() && max.is_finite());
            }
            other => panic!("{name} is not a small distribution: {other:?}"),
        }
        assert_eq!(keys_of(&result, name), ["count", "max", "median", "min"]);
    }
    // The end-to-end figure counts the complete turns only: the turn that went
    // through no part is not in it.
    match result.metrics.get("e2e_ms") {
        Some(Metric::Distribution(distribution)) => assert_eq!(distribution.count(), 1),
        other => panic!("e2e_ms is not a distribution: {other:?}"),
    }
    assert!(result.validate().is_ok());
}

#[test]
fn a_run_with_a_hundred_samples_carries_its_percentiles() {
    // The rule the other way round: at or above a hundred samples the
    // percentiles are measured, not withheld.
    let mut measurement = measurement();
    measurement.voice.turns = (1_u64..=100).map(complete_turn).collect();
    measurement.voice.complete_turns = 100;
    measurement.voice.turn_failures = 0;
    let result = build_result(
        &measurement,
        machine(),
        "2026-10-21T09-15-00Z",
        Profile::Dev,
        "e2e-tone@1",
    )
    .expect("a valid result");

    for name in [
        "endpoint_ms",
        "stt_ms",
        "llm_first_sentence_ms",
        "tts_first_ms",
        "e2e_ms",
    ] {
        match result.metrics.get(name) {
            Some(Metric::Distribution(Distribution::Percentiles {
                count,
                p50,
                p95,
                p99,
                ..
            })) => {
                assert_eq!(*count, 100);
                assert!(p50.is_finite() && p95.is_finite() && p99.is_finite());
            }
            other => panic!("{name} is not a distribution with percentiles: {other:?}"),
        }
        assert_eq!(
            keys_of(&result, name),
            ["count", "max", "min", "p50", "p95", "p99"]
        );
    }
    assert!(result.validate().is_ok());
}

#[test]
fn a_run_that_measured_no_turn_is_a_failure() {
    let mut measurement = measurement();
    measurement.voice.turns.clear();
    measurement.voice.complete_turns = 0;
    let error = build_result(
        &measurement,
        machine(),
        "2026-10-21T09-15-00Z",
        Profile::Dev,
        "e2e-tone@1",
    )
    .expect_err("a run without a turn is a failure");
    assert!(error.to_string().contains("measured no"), "{error}");
}

#[test]
fn a_run_without_a_speech_engine_is_a_failure() {
    let mut measurement = measurement();
    measurement.voice.stt = None;
    measurement.voice.tts = None;
    let error = build_result(
        &measurement,
        machine(),
        "2026-10-21T09-15-00Z",
        Profile::Dev,
        "e2e-tone@1",
    )
    .expect_err("a run without an engine is a failure");
    assert!(error.to_string().contains("engine"), "{error}");
}

#[test]
fn the_work_directory_is_its_own_and_not_the_owners() {
    let path = default_work_dir("2026-10-21T09-15-00Z");
    assert!(
        path.ends_with("lumingo-e2e/2026-10-21T09-15-00Z"),
        "{}",
        path.display()
    );
    assert!(!path.ends_with(".env"), "{}", path.display());
    assert_ne!(path, PathBuf::from("benchmarks/results"));
}

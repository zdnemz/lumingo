#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

//! FR-V8: the recorder that writes a turn's latency parts into `perf_samples`.
//!
//! The voice loop measures the five parts of a turn; these tests check that the
//! recorder turns them into the rows the diagnostics page reads back.

mod common;

use app_core::AppCore;
use app_core::voice::LatencyRecord;
use common::test_core;
use storage::{NewSession, PerfSample, Session, SessionKind, Timestamp};

/// The metric names the diagnostics reader reads back.
const METRICS: [&str; 5] = [
    "endpoint_ms",
    "stt_ms",
    "llm_first_sentence_ms",
    "tts_first_ms",
    "e2e_ms",
];
/// The name the output part would have if it had a row of its own. It has
/// none: it is inside the end-to-end sum.
const OUTPUT_METRIC: &str = "output_start_ms";

/// The rows of one metric, from the beginning of time.
async fn rows(core: &AppCore, metric: &str) -> Vec<PerfSample> {
    let since = Timestamp::parse("2020-01-01T00:00:00.000Z").expect("timestamp");
    core.database()
        .diagnostics()
        .perf_samples(metric, &since)
        .await
        .expect("samples")
}

/// The number of rows the recorder wrote, over every metric it may write.
async fn total_rows(core: &AppCore) -> usize {
    let mut total = 0;
    for metric in METRICS {
        total += rows(core, metric).await.len();
    }
    total
}

/// A session to hang the samples from: the rows point at a real session.
async fn seed_session(core: &AppCore) -> Session {
    core.database()
        .sessions()
        .create(&NewSession {
            profile_id: core.profile_id(),
            kind: SessionKind::Conversation,
            unit_id: None,
            activity_id: None,
            mode: None,
            provider_profile_id: None,
            app_version: "0.0.0-test".to_owned(),
            started_at: core.clock().now(),
        })
        .await
        .expect("session")
}

/// A turn that went through all five steps.
fn full_record(turn: u64) -> LatencyRecord {
    LatencyRecord {
        turn,
        endpointing_wait_ms: Some(608.0),
        stt_finalise_ms: Some(700.0),
        llm_first_sentence_ms: Some(900.0),
        tts_first_sentence_ms: Some(300.0),
        output_start_ms: Some(50.0),
        sum_ms: 2_558.0,
        complete: true,
    }
}

#[tokio::test]
async fn a_complete_turn_writes_its_four_parts_and_one_end_to_end_row() {
    let t = test_core().await;
    let session = seed_session(&t.core).await;

    t.core
        .record_turn_latency(session.id, 3, &full_record(3), "floor")
        .await
        .expect("record");

    for (metric, value_ms) in [
        ("endpoint_ms", 608.0),
        ("stt_ms", 700.0),
        ("llm_first_sentence_ms", 900.0),
        ("tts_first_ms", 300.0),
    ] {
        let samples = rows(&t.core, metric).await;
        assert_eq!(samples.len(), 1, "{metric}");
        let sample = &samples[0];
        assert_eq!(sample.metric, metric);
        assert_eq!(sample.value_ms, value_ms);
        assert_eq!(sample.session_id, Some(session.id));
        assert_eq!(sample.turn_seq, Some(3));
        assert_eq!(sample.profile_tag, "floor");
        assert_eq!(sample.created_at, t.clock_now());
    }

    let e2e = rows(&t.core, "e2e_ms").await;
    assert_eq!(e2e.len(), 1);
    assert_eq!(e2e[0].value_ms, 2_558.0);
    assert_eq!(e2e[0].session_id, Some(session.id));
    assert_eq!(e2e[0].turn_seq, Some(3));
    assert_eq!(e2e[0].profile_tag, "floor");

    // The output part is inside the sum, so it has no row of its own.
    assert!(rows(&t.core, OUTPUT_METRIC).await.is_empty());
    // Five rows in all: four parts and the sum.
    assert_eq!(total_rows(&t.core).await, 5);
}

#[tokio::test]
async fn a_part_the_turn_did_not_go_through_writes_no_row() {
    let t = test_core().await;
    let session = seed_session(&t.core).await;
    // The utterance ended but the transcript never came, so there is no STT time.
    let record = LatencyRecord {
        stt_finalise_ms: None,
        sum_ms: 1_858.0,
        complete: false,
        ..full_record(1)
    };

    t.core
        .record_turn_latency(session.id, 1, &record, "dev")
        .await
        .expect("record");

    assert!(rows(&t.core, "stt_ms").await.is_empty());
    assert_eq!(rows(&t.core, "endpoint_ms").await.len(), 1);
    assert_eq!(rows(&t.core, "llm_first_sentence_ms").await.len(), 1);
    assert_eq!(rows(&t.core, "tts_first_ms").await.len(), 1);
    assert_eq!(total_rows(&t.core).await, 3);
}

#[tokio::test]
async fn a_turn_that_is_not_complete_writes_no_end_to_end_row() {
    let t = test_core().await;
    let session = seed_session(&t.core).await;
    // A typed turn: the learner wrote the sentence, so no endpointing and no
    // speech in or out.
    let record = LatencyRecord {
        endpointing_wait_ms: None,
        stt_finalise_ms: None,
        llm_first_sentence_ms: Some(1_000.0),
        tts_first_sentence_ms: None,
        output_start_ms: None,
        sum_ms: 1_000.0,
        complete: false,
        turn: 2,
    };

    t.core
        .record_turn_latency(session.id, 2, &record, "dev")
        .await
        .expect("record");

    assert_eq!(rows(&t.core, "llm_first_sentence_ms").await.len(), 1);
    assert!(rows(&t.core, "e2e_ms").await.is_empty());
    assert_eq!(total_rows(&t.core).await, 1);
}

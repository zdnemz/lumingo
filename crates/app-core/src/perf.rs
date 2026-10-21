//! FR-V8: the recorder that writes a turn's latency parts into `perf_samples`.
//!
//! The voice loop measures the five parts of a turn and the diagnostics page
//! reads the same numbers back out of the database. This module is the join
//! between the two: it turns one [`LatencyRecord`] into the rows the reader
//! expects, so the "speed of each step" panel has something to show.
//!
//! The metric names are the ones `crate::diagnostics` reads back. `output_start`
//! gets no row of its own: it is already inside `e2e_ms`, the sum of the five
//! parts, and a sixth name would be read by nobody.
//!
//! A part is written when the turn went through it. The end-to-end row is
//! written only for a complete turn, because a sum over the parts that happen
//! to be there is not an end-to-end time.

use storage::{NewPerfSample, Timestamp};

use crate::core::AppCore;
use crate::error::CoreResult;
use crate::voice::LatencyRecord;

/// The metric names the diagnostics reader reads back.
const METRIC_ENDPOINT: &str = "endpoint_ms";
const METRIC_STT: &str = "stt_ms";
const METRIC_LLM_FIRST_SENTENCE: &str = "llm_first_sentence_ms";
const METRIC_TTS_FIRST: &str = "tts_first_ms";
const METRIC_E2E: &str = "e2e_ms";

impl AppCore {
    /// Records one turn's latency parts as `perf_samples` rows.
    ///
    /// `session_id` and `turn` say which turn this is, and `profile_tag` is the
    /// hardware label the caller measured at startup (`dev` or `floor`). The
    /// timestamp is the core's own clock, so the rows line up with the rest of
    /// what the server stored.
    pub async fn record_turn_latency(
        &self,
        session_id: i64,
        turn: u64,
        record: &LatencyRecord,
        profile_tag: &str,
    ) -> CoreResult<()> {
        let created_at: Timestamp = self.clock().now();
        let turn_seq = Some(i64::try_from(turn).unwrap_or(i64::MAX));

        let mut rows: Vec<(&str, f64)> = [
            (METRIC_ENDPOINT, record.endpointing_wait_ms),
            (METRIC_STT, record.stt_finalise_ms),
            (METRIC_LLM_FIRST_SENTENCE, record.llm_first_sentence_ms),
            (METRIC_TTS_FIRST, record.tts_first_sentence_ms),
        ]
        .into_iter()
        // A part the turn did not go through has no time to record.
        .filter_map(|(metric, value_ms)| value_ms.map(|value_ms| (metric, value_ms)))
        .collect();
        if record.complete {
            rows.push((METRIC_E2E, record.sum_ms));
        }

        for (metric, value_ms) in rows {
            self.db
                .diagnostics()
                .record_perf_sample(&NewPerfSample {
                    session_id: Some(session_id),
                    turn_seq,
                    metric: metric.to_owned(),
                    value_ms,
                    profile_tag: profile_tag.to_owned(),
                    created_at,
                })
                .await?;
        }
        Ok(())
    }
}

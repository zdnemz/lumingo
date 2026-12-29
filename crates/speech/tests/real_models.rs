//! The three real models together: the voice says a sentence, the VAD has to
//! notice it, and the recogniser has to write it down.
//!
//! Needs the native library (`node scripts/sherpa-lib.mjs`) and a folder with
//! the first model of each role from `models/manifest.toml`, laid out as the
//! app stores them (`<folder>/<model id>/<file>`):
//!
//! ```text
//! LUMINGO_MODELS_DIR=<folder> cargo test --release -p speech \
//!   --features sherpa --test real_models -- --ignored --nocapture
//! ```
#![cfg(feature = "sherpa")]

use std::path::PathBuf;
use std::time::Instant;

use speech::{
    CancelFlag, PcmChunk, SHERPA_VAD_FRAME_SAMPLES, SPEECH_SAMPLE_RATE, SherpaStt, SherpaSttConfig,
    SherpaSttModel, SherpaTts, SherpaTtsConfig, SherpaTtsModel, SherpaVad, SherpaVadConfig,
    SttEngine, TtsEngine, Vad,
};

const SENTENCE: &str = "The weather is nice today, so we will walk to the market.";

/// Straight lines between samples: good enough to be understood.
fn at_speech_rate(chunk: &PcmChunk) -> Vec<f32> {
    let step = f64::from(chunk.sample_rate) / f64::from(SPEECH_SAMPLE_RATE);
    let count = (chunk.samples.len() as f64 / step) as usize;
    (0..count)
        .map(|i| {
            let at = i as f64 * step;
            let left = at as usize;
            let a = chunk.samples[left];
            let b = chunk.samples.get(left + 1).copied().unwrap_or(a);
            a + (b - a) * (at - left as f64) as f32
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .map(str::to_lowercase)
        .collect()
}

#[test]
#[ignore = "needs the native library and the model files"]
fn what_the_voice_says_is_heard_and_written_down() {
    let models = PathBuf::from(std::env::var("LUMINGO_MODELS_DIR").expect("LUMINGO_MODELS_DIR"));
    let voice = |name: &str| models.join("tts-supertonic-3").join(name);
    let whisper = |name: &str| models.join("stt-whisper-base-en").join(name);

    let start = Instant::now();
    let mut tts = SherpaTts::load(&SherpaTtsConfig::new(
        SherpaTtsModel::Supertonic {
            duration_predictor: voice("duration_predictor.int8.onnx"),
            text_encoder: voice("text_encoder.int8.onnx"),
            vector_estimator: voice("vector_estimator.int8.onnx"),
            vocoder: voice("vocoder.int8.onnx"),
            tts_json: voice("tts.json"),
            unicode_indexer: voice("unicode_indexer.bin"),
            voice_style: voice("voice.bin"),
        },
        4,
    ))
    .expect("the voice loads");
    println!("voice loaded in {:?}", start.elapsed());

    let start = Instant::now();
    let chunk = tts
        .synthesize(SENTENCE, &CancelFlag::new())
        .expect("the voice speaks");
    println!(
        "{} ms of sound at {} Hz in {:?}",
        chunk.duration_ms(),
        chunk.sample_rate,
        start.elapsed()
    );
    assert!((1_500..15_000).contains(&chunk.duration_ms()));
    let sound = at_speech_rate(&chunk);

    let mut vad = SherpaVad::load(&SherpaVadConfig::new(
        models.join("vad-silero/silero_vad.onnx"),
    ))
    .expect("the VAD loads");
    let silence = [0.0; SHERPA_VAD_FRAME_SAMPLES];
    for _ in 0..30 {
        assert_eq!(vad.push_frame(&silence).expect("a frame"), 0.0);
    }
    let frames = sound.chunks_exact(SHERPA_VAD_FRAME_SAMPLES);
    let total = frames.len();
    let heard = frames
        .filter(|frame| vad.push_frame(frame).expect("a frame") > 0.5)
        .count();
    println!("speech in {heard} of {total} frames");
    assert!(heard * 2 > total, "speech in {heard} of {total} frames");

    let mut stt = SherpaStt::load(&SherpaSttConfig::new(
        SherpaSttModel::Whisper {
            encoder: whisper("base.en-encoder.int8.onnx"),
            decoder: whisper("base.en-decoder.int8.onnx"),
            tokens: whisper("base.en-tokens.txt"),
            language: "en".to_owned(),
        },
        4,
    ))
    .expect("the recogniser loads");
    let start = Instant::now();
    stt.start().expect("start");
    stt.feed(&sound).expect("feed");
    let written = stt.finish(&CancelFlag::new()).expect("a transcript").text;
    println!("written down in {:?}: {written}", start.elapsed());
    assert_eq!(words(&written), words(SENTENCE));
}

# speech

Engine traits (`Vad`, `SttEngine`, `TtsEngine`), `CancelFlag`, `EngineInfo`, and
the pieces that sit between the audio path and an engine.

| Module | What it does | Verified |
|---|---|---|
| `endpoint` | `Endpointer` (pure logic over frame probabilities) and `UtteranceSegmenter` (adds pre-roll and the audio). 300 ms pre-roll, 200 ms minimum speech, 400 to 900 ms end silence (default 600), forced end at 30 s. | Table-driven unit tests |
| `stt_worker` | `SttWorker`: engine on its own thread, bounded input queue (default 4, a full queue hands the job back and is counted), warm-up after load, one terminal event per utterance, per-job and shutdown cancellation. | Unit tests with a fake engine |
| `tts_worker` | `TtsWorker`: engine on its own thread over sentence strings, bounded input queue (default 8) and bounded audio output (default 8, the worker waits rather than drops), `TtsTurn` numbers sentences and cancels a whole reply. The sentence chunker lives in `crates/tutor-engine/src/chunker.rs` and feeds this worker. | Unit tests with a fake engine |
| `sherpa_config` | Which files each sherpa-onnx model family needs, and the checks that run before the native library loads them. | Unit tests |
| `sherpa` (feature `sherpa`) | `SherpaVad`, `SherpaStt`, `SherpaTts` over sherpa-onnx 1.13.8. | One test with real models, run by hand |

## The `sherpa` feature

It is off by default. `node scripts/sherpa-lib.mjs` makes the native library it
links, without espeak-ng (GPL-3.0); see `docs/MODELS.md`. Only voices that need
no espeak-ng can be used, which today means Supertonic.

`tests/real_models.rs` lets the voice say a sentence and the recogniser write it
down. It is ignored by default because it needs the model files. It passed on
2026-12-29 on Linux and on Windows 11 with Silero, Whisper base.en and
Supertonic 3. The Moonshine and Parakeet adapters have never loaded a model.

Known limits, read from the 1.13.8 source:

- The wrapper's VAD reports `detected()`, not a probability per frame.
  `SherpaVad` returns 0.0 or 1.0, so the endpointer's hysteresis has nothing to
  work on and sherpa's own minimum durations add to ours. A real probability
  needs Silero through `ort`. The owner decides after the F2 run.
- The wrapper panics on a NUL byte in a path or in text. Configurations are
  validated first and NULs are removed from text.
- An offline decode is one native call that cannot be interrupted. Cancellation
  is checked before and after it.

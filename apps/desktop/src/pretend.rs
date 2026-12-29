//! Pretend sound, to try the voice screens on a computer without speech models:
//! a microphone that hums, a voice that beeps, and a recogniser that reads from a
//! list. Only with the `pretend-voice` feature, which no release build enables.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use app_core::engines::testing::{FakeSpeech, fake_engines};
use app_core::engines::{EngineProblem, Engines, PartStatus, SpeechSource, SpeechStatus, file};
use app_core::voice::{ListenParts, TtsLoad};

const SAID: [&str; 6] = [
    "Hello Lumi, my name is Arif.",
    "I am like cook fried rice on the weekend.",
    "Yesterday I go to the market with my sister.",
    "We buy some fish and vegetables.",
    "It was very delicious.",
    "Thank you, see you tomorrow.",
];

/// Like the real engines, it needs the models that the engines file names.
struct Pretend {
    speech: Arc<FakeSpeech>,
    file: PathBuf,
}

impl SpeechSource for Pretend {
    fn status(&self) -> SpeechStatus {
        let named = std::fs::read_to_string(&self.file).unwrap_or_default();
        let part = |section: &str| {
            if named.contains(section) {
                PartStatus::Configured
            } else {
                PartStatus::Missing("no speech model is installed".to_owned())
            }
        };
        SpeechStatus {
            vad: part("[vad]"),
            stt: part("[stt]"),
            tts: part("[tts]"),
        }
    }

    fn listen(&self) -> Result<ListenParts, EngineProblem> {
        self.speech.listen()
    }

    fn tts(&self) -> Result<TtsLoad, EngineProblem> {
        self.speech.tts()
    }
}

pub fn engines(data_dir: &Path) -> Engines {
    let fake = fake_engines(&SAID);
    let microphone = fake.audio.backend.inner.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            microphone.set_input_tone(Some(220.));
            std::thread::sleep(Duration::from_secs(2));
            microphone.set_input_tone(None);
        }
    });
    Engines::new(
        Ok(fake.audio.registry),
        Ok(Arc::new(Pretend {
            speech: fake.speech,
            file: data_dir.join(file::ENGINES_FILE),
        })),
        None,
    )
}

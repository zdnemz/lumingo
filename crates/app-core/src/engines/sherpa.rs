//! The sherpa-onnx engines, named by the engines file.

use std::path::PathBuf;

use speech::{
    SherpaStt, SherpaSttConfig, SherpaTts, SherpaTtsConfig, SherpaVad, SherpaVadConfig, SttEngine,
    TtsEngine,
};

use super::file::{self, EnginesFile};
use super::{EngineOptions, EngineProblem, PartStatus, SpeechSource, SpeechStatus};
use crate::voice::{ListenParts, TtsLoad};

/// The speech engines an engines file names. The file is read again each time,
/// so a model that was downloaded while the program runs can be used at once.
pub struct SherpaSource {
    path: PathBuf,
    base: PathBuf,
}

impl SherpaSource {
    /// A path in the file that is not absolute is resolved against the models folder.
    pub(super) fn new(options: &EngineOptions) -> Self {
        Self {
            path: options
                .engines_file
                .clone()
                .unwrap_or_else(|| options.data_dir.join(file::ENGINES_FILE)),
            base: options.data_dir.join("models"),
        }
    }

    /// `Err` is a sentence without a path.
    fn read(&self) -> Result<EnginesFile, String> {
        let text = std::fs::read_to_string(&self.path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "no speech model is installed".to_owned()
            } else {
                format!("the engines file cannot be read ({:?})", error.kind())
            }
        })?;
        file::parse(&text, Some(&self.base))
    }
}

fn status_of<E>(
    section: &Option<E>,
    name: &str,
    validate: impl Fn(&E) -> Result<(), speech::SherpaConfigError>,
) -> PartStatus {
    match section {
        None => PartStatus::Missing(format!("the engines file has no [{name}] section")),
        Some(config) => match validate(config) {
            Ok(()) => PartStatus::Configured,
            Err(error) => PartStatus::Missing(file::sentence(&error)),
        },
    }
}

fn missing(section: &str) -> EngineProblem {
    EngineProblem(format!("the engines file has no [{section}] section"))
}

impl SpeechSource for SherpaSource {
    fn status(&self) -> SpeechStatus {
        match self.read() {
            Ok(EnginesFile { vad, stt, tts }) => SpeechStatus {
                vad: status_of(&vad, "vad", SherpaVadConfig::validate),
                stt: status_of(&stt, "stt", SherpaSttConfig::validate),
                tts: status_of(&tts, "tts", SherpaTtsConfig::validate),
            },
            Err(reason) => SpeechStatus {
                vad: PartStatus::Missing(reason.clone()),
                stt: PartStatus::Missing(reason.clone()),
                tts: PartStatus::Missing(reason),
            },
        }
    }

    fn listen(&self) -> Result<ListenParts, EngineProblem> {
        let EnginesFile { vad, stt, .. } = self.read().map_err(EngineProblem)?;
        let vad_config = vad.ok_or_else(|| missing("vad"))?;
        let stt_config = stt.ok_or_else(|| missing("stt"))?;
        let vad = SherpaVad::load(&vad_config)
            .map_err(|error| EngineProblem(format!("the VAD did not load: {error}")))?;
        Ok(ListenParts {
            vad: Box::new(vad),
            stt: Box::new(move || {
                SherpaStt::load(&stt_config).map(|engine| Box::new(engine) as Box<dyn SttEngine>)
            }),
        })
    }

    fn tts(&self) -> Result<TtsLoad, EngineProblem> {
        let EnginesFile { tts, .. } = self.read().map_err(EngineProblem)?;
        let config = tts.ok_or_else(|| missing("tts"))?;
        Ok(Box::new(move || {
            SherpaTts::load(&config).map(|engine| Box::new(engine) as Box<dyn TtsEngine>)
        }))
    }
}

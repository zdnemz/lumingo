//! The sherpa-onnx engines, named by a TOML file. Its form is described in
//! `app_core::engines::file`; paths in it are read from the working directory.
//! Paths are checked by the speech crate before the native library sees them.

use std::path::Path;

use app_core::engines::file;
use app_core::voice::{ListenParts, TtsLoad};
use speech::{SherpaStt, SherpaTts, SherpaVad, SttEngine, TtsEngine};

use crate::engines::{Need, Problem};

/// Reads the engines file and prepares what the run needs. The recogniser and
/// the synthesiser load on their worker threads; the VAD loads here.
pub fn load(
    need: Need,
    file: Option<&Path>,
) -> Result<(Option<ListenParts>, Option<TtsLoad>), Problem> {
    let path = file.ok_or_else(|| {
        Problem(
            "speech models are named by a TOML file: pass --engines <file> (see tools/tutor-cli/README.md for its form)"
                .to_owned(),
        )
    })?;
    let text = std::fs::read_to_string(path)
        .map_err(|error| Problem(format!("cannot read {}: {error}", path.display())))?;
    let file = file::parse(&text, None)
        .map_err(|error| Problem(format!("{}: {error}", path.display())))?;

    let listen = if need.listen {
        let vad = file
            .vad
            .ok_or_else(|| Problem("the engines file has no [vad] section".to_owned()))?;
        let stt = file
            .stt
            .ok_or_else(|| Problem("the engines file has no [stt] section".to_owned()))?;
        let vad = SherpaVad::load(&vad)
            .map_err(|error| Problem(format!("the VAD did not load: {error}")))?;
        Some(ListenParts {
            vad: Box::new(vad),
            stt: Box::new(move || {
                SherpaStt::load(&stt).map(|engine| Box::new(engine) as Box<dyn SttEngine>)
            }),
        })
    } else {
        None
    };
    let tts = if need.speak {
        let config = file
            .tts
            .ok_or_else(|| Problem("the engines file has no [tts] section".to_owned()))?;
        Some(Box::new(move || {
            SherpaTts::load(&config).map(|engine| Box::new(engine) as Box<dyn TtsEngine>)
        }) as TtsLoad)
    } else {
        None
    };
    Ok((listen, tts))
}

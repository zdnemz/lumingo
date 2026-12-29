//! Runs the core without a window and takes commands on stdin.
//!
//! The benchmark harness starts this as a child process and reads its working
//! set, so what is measured is the learning engine on its own. Build it with
//! `cargo build --release -p app-core --example session_host`.
//!
//! One JSON object a line each way. A command is one of
//! `{"do":"start","topic":…}`, `{"do":"text","id":…,"text":…}`,
//! `{"do":"state"}`, `{"do":"resume","id":…}` and `{"do":"stop","id":…}`. The
//! answer is `{"ok":…}` or `{"error":…}`. The first line says that the core is
//! open. The program ends when stdin closes.

use std::error::Error;
use std::io::{BufRead, Write};
use std::path::PathBuf;

use app_core::api::{SessionKind, StartSessionRequest, StopRequest, TopicChoice};
use app_core::engines::{EngineOptions, Engines};
use app_core::{AppCore, CoreConfig, SessionManager};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Command {
    Start { topic: String },
    Text { id: i64, text: String },
    State,
    Resume { id: i64 },
    Stop { id: i64 },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(data_dir), Some(curriculum), Some(manifest)) =
        (args.next(), args.next(), args.next())
    else {
        return Err("usage: session_host <data folder> <units folder> <model manifest>".into());
    };
    let mut config = CoreConfig::new(data_dir.clone(), curriculum);
    config.models_manifest = manifest;
    let core = AppCore::open(config).await?;
    let engines = Engines::detect(&EngineOptions {
        data_dir,
        engines_file: None,
    });
    SessionManager::attach(&core, engines).await?;
    say(&json!({ "ok": "ready" }))?;

    // One command at a time: the harness waits for each answer.
    for line in std::io::stdin().lock().lines() {
        let answer = match serde_json::from_str(&line?) {
            Ok(command) => run(&core, command).await,
            Err(error) => Err(error.into()),
        };
        say(&match answer {
            Ok(value) => json!({ "ok": value }),
            Err(error) => json!({ "error": error.to_string() }),
        })?;
    }
    core.close().await?;
    Ok(())
}

async fn run(core: &AppCore, command: Command) -> Result<Value, Box<dyn Error>> {
    fn value(answer: impl Serialize) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::to_value(answer)?)
    }
    match command {
        Command::Start { topic } => {
            let request = StartSessionRequest {
                kind: SessionKind::TextChat,
                unit_id: None,
                activity_id: None,
                mode: None,
                topic: Some(TopicChoice::Typed { text: topic }),
                level: None,
                speak: None,
            };
            value(core.start_session(request).await?)
        }
        Command::Text { id, text } => value(core.send_text(id, text).await?),
        Command::State => value(core.snapshot()),
        Command::Resume { id } => value(core.resume_session(id).await?),
        Command::Stop { id } => value(core.stop_session(id, StopRequest { cancel: false }).await?),
    }
}

fn say(answer: &Value) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{answer}")?;
    out.flush()
}

//! The learning engine behind the window. The core runs on Tokio and the window
//! on GPUI's own loop, so each call is spawned on Tokio and awaited from a view.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context as _, Result};
use app_core::api::{DownloadRequest, DownloadState, ServerEvent};
use app_core::engines::EngineOptions;
#[cfg(not(feature = "pretend-voice"))]
use app_core::engines::Engines;
use app_core::{
    AppCore, CoreConfig, CoreResult, SessionManager, default_curriculum_dir, default_data_dir,
};
use clap::Parser;
use gpui_kit::{Context, Window};
use tokio::runtime::Handle;
use tokio::sync::broadcast::error::RecvError;

#[derive(Debug, Clone, Parser)]
#[command(name = "lumingo-desktop", version, about = "Lumingo")]
pub struct Args {
    /// Folder for the database, `providers.toml` and recordings. Default: the
    /// per-user data folder (`%LOCALAPPDATA%\Lumingo` on Windows).
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Folder of unit files. Default: `curriculum/units` next to the executable,
    /// otherwise in the working directory.
    #[arg(long)]
    curriculum_dir: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Backend {
    core: Arc<AppCore>,
    runtime: Handle,
    /// How much of a running download is here, and how much it is, in bytes. Kept
    /// here because the download goes on when its page is left.
    fetched: Arc<Mutex<Option<(u64, u64)>>>,
}

impl Args {
    /// Where the learner's data is, or `None` when the system names no folder.
    pub fn data_dir(&self) -> Option<PathBuf> {
        self.data_dir.clone().or_else(default_data_dir)
    }
}

impl Backend {
    /// For what the core answers at once. Anything else goes through [`Self::run`].
    pub fn core(&self) -> &AppCore {
        &self.core
    }

    /// Calls the view with every event of the core, until the view is gone.
    /// Events can be lost when the window is slow, so a view reads the state from
    /// the core and takes an event only as the sign that it changed.
    pub fn listen<V: 'static>(
        &self,
        window: &Window,
        cx: &Context<V>,
        mut then: impl FnMut(&mut V, ServerEvent, &mut Window, &mut Context<V>) + 'static,
    ) {
        let mut events = self.core.events().subscribe();
        cx.spawn_in(window, async move |view, cx| {
            loop {
                let event = match events.recv().await {
                    Ok(event) => event,
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                };
                if view
                    .update_in(cx, |view, window, cx| then(view, event, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub async fn open(args: Args, runtime: Handle) -> Result<Self> {
        // The future of a start is not `Send`, so it runs whole on one thread.
        let inside = runtime.clone();
        let core = runtime
            .spawn_blocking(move || inside.block_on(open_core(args)))
            .await
            .context("the start of the learning engine did not finish")??;
        Ok(Self {
            core,
            runtime,
            fetched: Arc::default(),
        })
    }

    /// Runs `work` on the core, then `then` back in the view. A view that is gone
    /// by that time is not called.
    pub fn run<V, T, F>(
        &self,
        window: &Window,
        cx: &Context<V>,
        work: impl FnOnce(Arc<AppCore>) -> F,
        then: impl FnOnce(&mut V, Result<T>, &mut Window, &mut Context<V>) + 'static,
    ) where
        V: 'static,
        T: Send + 'static,
        F: Future<Output = CoreResult<T>> + Send + 'static,
    {
        let task = self.runtime.spawn(work(Arc::clone(&self.core)));
        cx.spawn_in(window, async move |view, cx| {
            let result = match task.await {
                Ok(result) => result.map_err(anyhow::Error::from),
                Err(error) => Err(error.into()),
            };
            view.update_in(cx, |view, window, cx| then(view, result, window, cx))
                .ok();
        })
        .detach();
    }

    /// Stops what is being played, without waiting for it.
    pub fn hush(&self) {
        let core = Arc::clone(&self.core);
        self.runtime.spawn(async move {
            if let Err(error) = core.stop_speaking().await {
                tracing::warn!(%error, "the sound could not be stopped");
            }
        });
    }

    /// The bytes that are here and the bytes in all, while a download runs.
    pub fn fetched(&self) -> Option<(u64, u64)> {
        *self.fetched.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Downloads models one after the other. It ends early, without an error, when
    /// one is cancelled or fails: the events of the core say so.
    pub fn fetch(
        &self,
        wanted: Vec<(String, DownloadRequest)>,
        total: u64,
    ) -> impl Future<Output = CoreResult<()>> + Send + 'static {
        let (core, fetched) = (Arc::clone(&self.core), Arc::clone(&self.fetched));
        async move {
            let tell = |now| *fetched.lock().unwrap_or_else(PoisonError::into_inner) = now;
            tell(Some((0, total)));
            let done = fetch_all(&core, wanted, |got| tell(Some((got, total)))).await;
            tell(None);
            done
        }
    }

    /// Ends a running lesson and closes the database. It blocks, because the
    /// program exits as soon as its window has closed.
    pub fn close(&self) {
        if let Err(error) = self.runtime.block_on(self.core.close()) {
            tracing::warn!(%error, "the learning engine did not close cleanly");
        }
    }
}

async fn fetch_all(
    core: &AppCore,
    wanted: Vec<(String, DownloadRequest)>,
    tell: impl Fn(u64),
) -> CoreResult<()> {
    let mut events = core.events().subscribe();
    let mut before = 0;
    for (id, request) in wanted {
        core.download_model(&id, request).await?;
        let (mut file, mut now) = (0, 0);
        loop {
            match events.recv().await {
                Ok(ServerEvent::DownloadProgress {
                    model_id,
                    file_index,
                    bytes_done,
                    state,
                    ..
                }) if model_id == id => {
                    if file_index != file {
                        before += now;
                        file = file_index;
                    }
                    now = bytes_done;
                    tell(before + now);
                    match state {
                        DownloadState::Running => {}
                        DownloadState::Done => break,
                        DownloadState::Failed | DownloadState::Cancelled => return Ok(()),
                    }
                }
                Ok(_) => {}
                // The end may be among the events that were lost.
                Err(RecvError::Lagged(_)) => {
                    if !core.models().await?.models.iter().any(|m| m.downloading) {
                        break;
                    }
                }
                Err(RecvError::Closed) => return Ok(()),
            }
        }
        before += now;
    }
    Ok(())
}

async fn open_core(args: Args) -> Result<Arc<AppCore>> {
    let data_dir = args
        .data_dir()
        .context("no per-user data folder was found; pass --data-dir")?;
    let curriculum_dir = args.curriculum_dir.unwrap_or_else(default_curriculum_dir);
    let core = AppCore::open(CoreConfig::new(data_dir.clone(), curriculum_dir)).await?;
    let options = EngineOptions {
        data_dir,
        engines_file: None,
    };
    #[cfg(not(feature = "pretend-voice"))]
    let engines = tokio::task::spawn_blocking(move || Engines::detect(&options)).await?;
    #[cfg(feature = "pretend-voice")]
    let engines = crate::pretend::engines(&options.data_dir);
    SessionManager::attach(&core, engines).await?;
    Ok(core)
}

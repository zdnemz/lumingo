#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Lumingo as a native window: GPUI draws it, and the learning engine runs in
//! the same process. There is no server and no browser.

mod answer;
mod app;
mod backend;
mod chat;
mod connect;
mod copy;
mod field;
mod home;
mod lesson;
mod lessons;
mod lumi;
mod practice;
mod prefs;
#[cfg(feature = "pretend-voice")]
mod pretend;
mod progress;
mod read;
mod settings;
mod talk;
mod tokens;
mod ui;
mod voice;
mod write;

use std::borrow::Cow;

use anyhow::{Context as _, Result};
use clap::Parser;
use gpui_kit::prelude::*;
use gpui_kit::{App, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use tracing_subscriber::EnvFilter;

use crate::app::Lumingo;
use crate::backend::Args;
use crate::prefs::Prefs;

const WINDOW: Size<Pixels> = size(px(1120.), px(740.));
const SMALLEST: Size<Pixels> = size(px(720.), px(520.));

const FONTS: [&[u8]; 3] = [
    include_bytes!("../fonts/AtkinsonHyperlegibleNext-Regular.ttf"),
    include_bytes!("../fonts/AtkinsonHyperlegibleNext-Medium.ttf"),
    include_bytes!("../fonts/AtkinsonHyperlegibleNext-SemiBold.ttf"),
];

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .init();
    let args = Args::parse();
    // Lives until the window's loop returns.
    let runtime = tokio::runtime::Runtime::new().context("could not start the runtime")?;
    let handle = runtime.handle().clone();

    gpui_kit::application().run(move |cx: &mut App| {
        gpui_kit::init(cx);
        if let Err(error) = cx
            .text_system()
            .add_fonts(FONTS.iter().map(|font| Cow::Borrowed(*font)).collect())
        {
            tracing::warn!(%error, "the interface font could not be loaded");
        }
        let options = WindowOptions {
            window_bounds: Some(bounds(&args, cx)),
            window_min_size: Some(SMALLEST),
            titlebar: Some(TitlebarOptions {
                title: Some("Lumingo".into()),
                ..TitlebarOptions::default()
            }),
            app_id: Some("lumingo".to_owned()),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Lumingo::new(args, handle, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}

/// The size the window had last time, in the middle of the screen.
fn bounds(args: &Args, cx: &App) -> WindowBounds {
    let last = args.data_dir().and_then(|dir| Prefs::load(&dir).window);
    let mut wanted = last.map_or(WINDOW, |last| size(px(last.width), px(last.height)));
    if let Some(screen) = cx.primary_display() {
        wanted = wanted.min(&screen.bounds().size);
    }
    let bounds = Bounds::centered(None, wanted.max(&SMALLEST), cx);
    if last.is_some_and(|last| last.maximized) {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

//! The core of Lumingo: everything `apps/desktop` shows, without a window.
//!
//! The app calls one method here for each thing the learner does. Everything it
//! can do is therefore also reachable from a test or a command-line tool.
//!
//! # What lives here
//!
//! - [`api`]: every request, response and event type.
//! - [`hardware`]: memory and logical processors, as measured.
//! - [`events`]: the event bus.
//! - [`session`]: the boundary to session orchestration, which is not built in.
//! - [`AppCore`]: lifecycle and the typed command and query API.
//!
//! # Channels
//!
//! There is exactly one channel, the event bus of [`events`]. It is a Tokio
//! broadcast channel of capacity 64. When a client falls 64 events behind, the
//! oldest events are dropped for that client only, the sender never waits, and
//! the client is sent a fresh `Snapshot` instead of what it missed.
#![forbid(unsafe_code)]

pub mod api;
pub mod clock;
pub mod config;
mod core;
mod data;
mod diagnostics;
pub mod engines;
pub mod error;
pub mod estimates;
pub mod events;
pub mod hardware;
mod inspector;
mod models;
mod perf;
mod progress;
mod providers;
mod rewards;
pub mod session;
mod settings;
mod units;
pub mod voice;

pub use clock::{Clock, SystemClock};
pub use config::{CoreConfig, default_curriculum_dir, default_data_dir, default_models_manifest};
pub use core::AppCore;
pub use error::{CoreError, CoreResult};
pub use session::{SessionManager, SessionService};

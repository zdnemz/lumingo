//! How this window looks: kept in a small file next to the database, because it
//! belongs to this computer's screen and not to what was learned.

use std::path::{Path, PathBuf};

use curriculum::Level;
use gpui_kit::{App, Global, WindowBounds};
use serde::{Deserialize, Serialize};

const FILE: &str = "display.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// What the system uses.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    #[default]
    Normal,
    Large,
    Largest,
}

impl TextSize {
    pub fn scale(self) -> f32 {
        match self {
            Self::Normal => 1.,
            Self::Large => 1.2,
            Self::Largest => 1.4,
        }
    }

    pub fn bigger(self) -> Self {
        match self {
            Self::Normal => Self::Large,
            _ => Self::Largest,
        }
    }

    pub fn smaller(self) -> Self {
        match self {
            Self::Largest => Self::Large,
            _ => Self::Normal,
        }
    }
}

/// The size of the window when it was last closed. Not where it was: that
/// screen may be gone.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Frame {
    pub fn of(bounds: WindowBounds) -> Self {
        let size = bounds.get_bounds().size;
        Self {
            width: size.width.into(),
            height: size.height.into(),
            maximized: !matches!(bounds, WindowBounds::Windowed(_)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: ThemeChoice,
    pub text: TextSize,
    /// The level last picked for free practice.
    pub level: Level,
    pub window: Option<Frame>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            text: TextSize::default(),
            level: Level::A1,
            window: None,
        }
    }
}

impl Prefs {
    /// A file that is missing or damaged gives the defaults: nothing in it is
    /// worth refusing to start for.
    pub fn load(dir: &Path) -> Self {
        std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(self, dir: &Path) {
        let saved = serde_json::to_vec_pretty(&self)
            .map_err(std::io::Error::from)
            .and_then(|text| std::fs::write(dir.join(FILE), text));
        if let Err(error) = saved {
            tracing::warn!(%error, "the display settings could not be saved");
        }
    }
}

/// The settings in use, and the folder they are kept in.
pub struct Display {
    pub prefs: Prefs,
    dir: Option<PathBuf>,
}

impl Global for Display {}

impl Display {
    pub fn open(dir: Option<PathBuf>, cx: &mut App) {
        let prefs = dir.as_deref().map(Prefs::load).unwrap_or_default();
        cx.set_global(Self { prefs, dir });
    }

    pub fn of(cx: &App) -> Prefs {
        cx.global::<Self>().prefs
    }

    /// Where the learner's data is.
    pub fn dir(cx: &App) -> Option<PathBuf> {
        cx.global::<Self>().dir.clone()
    }

    pub fn change(cx: &mut App, change: impl FnOnce(&mut Prefs)) {
        let display = cx.global_mut::<Self>();
        change(&mut display.prefs);
        if let Some(dir) = &display.dir {
            display.prefs.save(dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_settings_come_back_and_a_damaged_file_gives_the_defaults() {
        let dir = std::env::temp_dir().join(format!("lumingo-prefs-{}", std::process::id()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert_eq!(Prefs::load(&dir), Prefs::default());
        let chosen = Prefs {
            theme: ThemeChoice::Dark,
            text: TextSize::Largest,
            level: Level::B1,
            window: Some(Frame {
                width: 1300.,
                height: 800.,
                maximized: true,
            }),
        };
        chosen.save(&dir);
        assert_eq!(Prefs::load(&dir), chosen);
        assert!(std::fs::write(dir.join(FILE), "{\"theme\":").is_ok());
        assert_eq!(Prefs::load(&dir), Prefs::default());
        assert!(std::fs::remove_dir_all(&dir).is_ok());
    }
}

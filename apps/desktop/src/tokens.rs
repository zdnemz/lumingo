//! Design tokens: the only place a colour, size or duration is written down.
//!
//! The direction is in `docs/intent/native-redesign.md`: calm, neutral, one
//! lantern-yellow accent, large text. Screens read [`Theme`] and the constants
//! below and never a raw value, so a change here reaches every screen.

use std::time::Duration;

use gpui_kit::{Hsla, Pixels, Rems, px, rgb};

/// The interface font. It was drawn to keep look-alike letters (I, l, 1) apart,
/// which matters to someone learning to spell. It has no phonetic symbols.
pub const FONT: &str = "Atkinson Hyperlegible Next";

// ---- Spacing: a 4 px base, wider steps as the groups get bigger ------------

pub const SPACE_1: Pixels = px(4.);
pub const SPACE_2: Pixels = px(8.);
pub const SPACE_3: Pixels = px(12.);
pub const SPACE_4: Pixels = px(16.);
pub const SPACE_5: Pixels = px(24.);
pub const SPACE_6: Pixels = px(32.);
pub const SPACE_7: Pixels = px(48.);
pub const SPACE_8: Pixels = px(72.);

// ---- Type: in rems, so the learner's text size moves all of it together ------

/// One rem at the normal text size.
pub const REM: Pixels = px(16.);

/// The app around the lessons: navigation, lists, settings, labels. Nothing is
/// smaller.
pub const TEXT_UI: Rems = Rems(0.9375);
/// Everything the learner reads and types in a lesson or a practice.
pub const TEXT_BODY: Rems = Rems(1.1875);
/// The question or sentence an activity is about, and the heading of a section.
pub const TEXT_LEAD: Rems = Rems(1.375);
/// The one title of a screen.
pub const TEXT_TITLE: Rems = Rems(2.);

pub const LEADING_BODY: f32 = 1.5;
pub const LEADING_TITLE: f32 = 1.2;

// ---- Shape -----------------------------------------------------------------

pub const RADIUS_CONTROL: Pixels = px(8.);
pub const RADIUS_PILL: Pixels = px(999.);
/// Height of an answer, a field and the main action.
pub const CONTROL_HEIGHT: Rems = Rems(2.75);
/// Height of the controls of the app itself: rows of a list, small buttons.
pub const CONTROL_HEIGHT_SMALL: Rems = Rems(2.25);
/// Width of the navigation, and of the same with icons only.
pub const SIDEBAR: Rems = Rems(13.);
pub const SIDEBAR_SMALL: Pixels = px(64.);
/// Width of the list next to what it opens.
pub const LIST: Rems = Rems(17.5);
/// Column of a lesson: about 65 characters of body text.
pub const COLUMN: Rems = Rems(40.);
/// The same column with its margins.
pub const COLUMN_PADDED: Rems = Rems(43.);
/// How far the text of a row or a quiet button is from its edge, border included.
/// Moved out by this much, the text lines up with the page.
pub const INSET: Pixels = px(17.);
/// Below this many rems the window is narrow: the navigation is icons only and
/// margins shrink.
pub const NARROW: f32 = 54.;
/// From this many rems on, a text and the work on it are next to each other.
pub const WIDE: f32 = 62.;

// ---- Motion: off when the system asks for reduced motion --------------------

/// Lumi's light settling on its new level.
pub const GLOW: Duration = Duration::from_millis(900);

/// The colours of one appearance. Fields are roles, not hues.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// The window.
    pub background: Hsla,
    /// Fields and options that sit on the window.
    pub surface: Hsla,
    /// The empty part of a progress track, a passage to read.
    pub sunken: Hsla,
    /// Lines that only separate.
    pub border: Hsla,
    /// The outline of something that can be pressed or typed in.
    pub control: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    /// Lantern yellow: the primary action, the progress made, Lumi. Fill only.
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    pub on_accent: Hsla,
    /// Behind a chosen option.
    pub accent_soft: Hsla,
    /// The accent where it has to be read as text or an outline.
    pub accent_text: Hsla,
    pub success: Hsla,
    pub success_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    /// The keyboard focus ring. Not the accent, so focus never looks chosen.
    pub focus: Hsla,
}

impl Theme {
    pub fn light() -> Self {
        Self {
            background: rgb(0xF4F6F7).into(),
            surface: rgb(0xFFFFFF).into(),
            sunken: rgb(0xE9EDEF).into(),
            border: rgb(0xD3DADE).into(),
            control: rgb(0x7C878E).into(),
            text: rgb(0x1A2126).into(),
            text_muted: rgb(0x55616A).into(),
            accent: rgb(0xF2B632).into(),
            accent_hover: rgb(0xF7C454).into(),
            accent_pressed: rgb(0xDFA31F).into(),
            on_accent: rgb(0x1A2126).into(),
            accent_soft: rgb(0xFFF1CC).into(),
            accent_text: rgb(0x7A5000).into(),
            success: rgb(0x1C6B45).into(),
            success_soft: rgb(0xDDF1E6).into(),
            danger: rgb(0xA8322D).into(),
            danger_soft: rgb(0xFBE5E2).into(),
            focus: rgb(0x1F5FA8).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            background: rgb(0x13181C).into(),
            surface: rgb(0x1C2328).into(),
            sunken: rgb(0x0E1215).into(),
            border: rgb(0x303A41).into(),
            control: rgb(0x74828B).into(),
            text: rgb(0xEDF1F3).into(),
            text_muted: rgb(0xA6B2BA).into(),
            accent: rgb(0xF2B632).into(),
            accent_hover: rgb(0xF7C454).into(),
            accent_pressed: rgb(0xDFA31F).into(),
            on_accent: rgb(0x1A2126).into(),
            accent_soft: rgb(0x3A2F14).into(),
            accent_text: rgb(0xF5C65C).into(),
            success: rgb(0x7BD3A2).into(),
            success_soft: rgb(0x17352A).into(),
            danger: rgb(0xF4A09A).into(),
            danger_soft: rgb(0x41211F).into(),
            focus: rgb(0x8CC2FF).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(colour: Hsla) -> f32 {
        let c = colour.to_rgb();
        let linear = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// WCAG 2.2: 7:1 for what the learner reads, 4.5:1 for other text, 3:1 for
    /// outlines and the focus ring, in both themes.
    #[test]
    fn every_pair_the_screens_use_is_readable() {
        for (name, t) in [("light", Theme::light()), ("dark", Theme::dark())] {
            let plain = [t.background, t.surface, t.sunken];
            let tinted = [t.accent_soft, t.success_soft, t.danger_soft];
            let mut pairs: Vec<(&str, Hsla, Hsla, f32)> = Vec::new();
            for back in plain.into_iter().chain(tinted) {
                pairs.push(("text", t.text, back, 7.0));
                pairs.push(("focus", t.focus, back, 3.0));
            }
            for back in plain {
                pairs.push(("muted text", t.text_muted, back, 4.5));
            }
            for back in [t.background, t.surface] {
                pairs.push(("control outline", t.control, back, 3.0));
                pairs.push(("accent text", t.accent_text, back, 4.5));
                pairs.push(("success", t.success, back, 4.5));
                pairs.push(("danger", t.danger, back, 4.5));
            }
            pairs.push(("accent text, chosen", t.accent_text, t.accent_soft, 4.5));
            pairs.push(("success, tinted", t.success, t.success_soft, 4.5));
            pairs.push(("danger, tinted", t.danger, t.danger_soft, 4.5));
            for fill in [t.accent, t.accent_hover, t.accent_pressed] {
                pairs.push(("button text", t.on_accent, fill, 4.5));
            }
            for (what, front, back, least) in pairs {
                let got = contrast(front, back);
                assert!(
                    got >= least,
                    "{name}: {what} is {got:.2}:1, needs {least}:1"
                );
            }
        }
    }
}

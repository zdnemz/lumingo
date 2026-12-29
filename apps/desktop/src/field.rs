//! A place to type: one line or several, with the same box everywhere.

use gpui_kit::base::input::{
    Input, InputAccessibility, InputEvent, InputState, Textarea, TextareaState,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Entity, Focusable, Hsla, Role, SharedString, Subscription, Window, div, px,
};

use crate::tokens::*;
use crate::ui::{Icon, Look, icon, say};

/// How a checked answer is shown.
pub type Mark = (Icon, Hsla);

#[derive(Clone)]
pub enum Field {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
}

impl Field {
    /// `label` is what a screen reader calls the field.
    pub fn line(
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let (label, value) = (label.into(), value.into());
        Self::Line(cx.new(|cx| {
            let mut state = InputState::new(window, cx).default_value(value);
            state.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput)).with_label(Some(label)),
            );
            state
        }))
    }

    /// A field that never shows what is typed, nor tells a screen reader.
    pub fn secret(label: impl Into<SharedString>, window: &mut Window, cx: &mut App) -> Self {
        let label = label.into();
        Self::Line(cx.new(|cx| {
            let mut state = InputState::new(window, cx).masked(true);
            state.set_accessibility(
                InputAccessibility::new(Some(Role::PasswordInput))
                    .with_label(Some(label))
                    .with_value_exposed(false),
            );
            state
        }))
    }

    /// `send` makes Enter hand in the text and Shift+Enter start a new line.
    pub fn area(
        label: impl Into<SharedString>,
        rows: (usize, usize),
        send: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let label = label.into();
        Self::Area(cx.new(|cx| {
            let mut state = TextareaState::new(window, cx)
                .auto_grow(rows.0, rows.1)
                .submit_on_enter(send);
            state.set_accessibility(
                InputAccessibility::new(Some(Role::MultilineTextInput)).with_label(Some(label)),
            );
            state
        }))
    }

    pub fn text(&self, cx: &App) -> String {
        match self {
            Self::Line(state) => state.read(cx).value().to_string(),
            Self::Area(state) => state.read(cx).value().to_string(),
        }
    }

    pub fn set(&self, text: impl Into<String>, window: &mut Window, cx: &mut App) {
        let text = text.into();
        match self {
            Self::Line(state) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
            Self::Area(state) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
        }
    }

    /// Hides or shows what is typed in a line.
    pub fn mask(&self, masked: bool, window: &mut Window, cx: &mut App) {
        if let Self::Line(state) = self {
            state.update(cx, |state, cx| state.set_masked(masked, window, cx));
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Line(state) => state.update(cx, |state, cx| state.focus(window, cx)),
            Self::Area(state) => state.update(cx, |state, cx| state.focus(window, cx)),
        }
    }

    /// Calls the view when the text changes or Enter is pressed.
    pub fn watch<V: 'static>(
        &self,
        window: &mut Window,
        cx: &mut Context<V>,
        mut then: impl FnMut(&mut V, &InputEvent, &mut Window, &mut Context<V>) + 'static,
    ) -> Subscription {
        match self {
            Self::Line(state) => {
                cx.subscribe_in(state, window, move |view, _, event, window, cx| {
                    then(view, event, window, cx);
                })
            }
            Self::Area(state) => {
                cx.subscribe_in(state, window, move |view, _, event, window, cx| {
                    then(view, event, window, cx);
                })
            }
        }
    }

    /// The field in its box, or what was typed once it is checked: plain text
    /// stays easy to read.
    pub fn draw(
        &self,
        typed: Option<&String>,
        mark: Option<Mark>,
        window: &Window,
        cx: &App,
    ) -> Div {
        let t = Look::of(cx).theme;
        let (focused, input) = match self {
            Self::Line(state) => (
                state.focus_handle(cx).is_focused(window),
                Input::new(state).into_any_element(),
            ),
            Self::Area(state) => (
                state.focus_handle(cx).is_focused(window),
                Textarea::new(state).into_any_element(),
            ),
        };
        let edge = match mark {
            Some((_, colour)) => colour,
            None if focused => t.focus,
            None => t.control,
        };
        let inside = match typed {
            Some(text) => say("typed", text.clone()).into_any_element(),
            None => input,
        };
        div()
            .flex()
            .items_center()
            .px(SPACE_4)
            .rounded(RADIUS_CONTROL)
            .border_2()
            .border_color(edge)
            .bg(t.surface)
            .child(div().flex_1().min_w_0().child(inside))
            .children(mark.map(|(sign, colour)| icon(sign, px(24.), colour)))
    }
}

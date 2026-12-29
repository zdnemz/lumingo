//! The few controls every screen is made of. They carry the tokens, so screens
//! only say what a control is for.

use std::rc::Rc;

use gpui_kit::base::{Button, Radio, RadioGroup, Scrollbar, ScrollbarAxis, ScrollbarMode, Tooltip};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyView, App, Axis, BoxShadow, Context, Div, ElementId, FontWeight, Global, Hsla,
    PathBuilder, Pixels, Role, ScrollHandle, SharedString, Stateful, Text, Window, canvas, div,
    point, px, relative, rems, transparent_black,
};

use crate::copy::Copy;
use crate::tokens::*;

/// The theme and the language in use, for every screen.
#[derive(Clone, Copy)]
pub struct Look {
    pub theme: Theme,
    pub copy: &'static Copy,
}

impl Global for Look {}

impl Look {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }
}

/// Text a screen reader can reach. The id is unique among its siblings.
pub fn say(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Text {
    Text::new(id.into(), text.into())
}

/// The one title of a screen.
pub fn title(text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div()
        .id("title")
        .role(Role::Heading)
        .aria_level(1)
        .aria_label(text.clone())
        .text_size(TEXT_TITLE)
        .line_height(relative(LEADING_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// The heading of a section.
pub fn heading(text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(text.clone())
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(text.clone())
        .text_size(TEXT_LEAD)
        .line_height(relative(LEADING_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Secondary text: a hint, a date, a count.
pub fn note(id: impl Into<ElementId>, text: impl Into<SharedString>, look: Look) -> Div {
    div()
        .text_size(TEXT_UI)
        .text_color(look.theme.text_muted)
        .child(say(id, text))
}

/// What went wrong, with a sign, so the colour is never alone.
pub fn problem(text: impl Into<SharedString>, look: Look) -> Div {
    signed(Icon::Cross, look.theme.danger, "problem", text)
}

/// That something worked.
pub fn success(text: impl Into<SharedString>, look: Look) -> Div {
    signed(Icon::Check, look.theme.success, "success", text)
}

fn signed(sign: Icon, colour: Hsla, id: &'static str, text: impl Into<SharedString>) -> Div {
    div()
        .max_w_full()
        .flex()
        .items_start()
        .gap(SPACE_2)
        .text_color(colour)
        .child(icon(sign, px(24.), colour))
        .child(div().flex_1().min_w_0().child(say(id, text)))
}

/// The sentence or question a task is about.
pub fn lead(text: &str, look: Look) -> Div {
    div()
        .text_size(TEXT_LEAD)
        .text_color(look.theme.text)
        .font_weight(FontWeight::MEDIUM)
        .child(say("lead", text.to_owned()))
}

/// A text to read. Each paragraph is its own block.
pub fn passage(text: &str, look: Look) -> Div {
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    div()
        .flex()
        .flex_col()
        .gap(SPACE_3)
        .p(SPACE_5)
        .rounded(RADIUS_CONTROL)
        .bg(look.theme.sunken)
        .children(
            lines
                .enumerate()
                .map(|(at, line)| div().child(say(("passage", at), line.to_owned()))),
        )
}

/// A visible label with its control below it.
pub fn labelled(label: &'static str, look: Look) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(SPACE_2)
        .child(note(label, label, look))
}

/// The keyboard focus: a ring outside the control, so nothing moves.
fn ring(look: Look) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(0.), look.theme.focus).spread_radius(px(2.))]
}

/// Whether the window has room for less than `rems`.
pub fn below(rems: f32, window: &Window) -> bool {
    window.viewport_size().width < window.rem_size() * rems
}

/// The left side of a place: its name, the rows, and what goes around them.
pub struct List {
    pub head: &'static str,
    pub above: Option<AnyElement>,
    pub rows: RadioGroup,
    pub below: Option<AnyElement>,
}

/// Where a list and what it opens were scrolled to.
#[derive(Default)]
pub struct Panes {
    list: ScrollHandle,
    detail: ScrollHandle,
}

impl Panes {
    /// Something else is open now: it starts at its top.
    pub fn turn(&mut self) {
        self.detail = ScrollHandle::new();
    }

    /// A place with a list on the left and what is chosen in it on the right.
    /// Each scrolls on its own, so the list never leaves the window.
    pub fn draw(&self, list: List, detail: Div, look: Look, window: &Window) -> Div {
        let List {
            head,
            above,
            rows,
            below: under,
        } = list;
        let t = look.theme;
        let narrow = below(NARROW, window);
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .h_full()
                    .w(if narrow { LIST * 0.8 } else { LIST })
                    .max_w(relative(0.42))
                    .bg(t.background)
                    .border_r_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(SPACE_3)
                            .px(SPACE_5)
                            .pt(SPACE_5)
                            .pb(SPACE_3)
                            .child(pane_title(head))
                            .children(above),
                    )
                    .child(scroll(
                        "list",
                        &self.list,
                        look,
                        div()
                            .px(SPACE_3)
                            .pb(SPACE_5)
                            .child(rows.aria_label(head).flex().flex_col().gap(px(2.)))
                            .children(under.map(|more| div().p(SPACE_3).child(more))),
                    )),
            )
            .child(
                div()
                    .id("detail")
                    .role(Role::Main)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(t.surface)
                    .child(scroll(
                        "detail",
                        &self.detail,
                        look,
                        detail
                            .flex()
                            .flex_col()
                            .items_stretch()
                            .gap(SPACE_5)
                            .w_full()
                            .max_w(COLUMN_PADDED)
                            .px(if narrow { SPACE_5 } else { SPACE_6 })
                            .py(SPACE_5),
                    )),
            )
    }
}

/// The name of a place, above its list.
fn pane_title(text: &'static str) -> Stateful<Div> {
    title(text).text_size(TEXT_LEAD)
}

/// One row of a list. The arrow keys move the choice. What the row shows is
/// added by the caller; `spoken` is all of it in words.
pub fn entry(
    (at, count): (usize, usize),
    chosen: bool,
    spoken: impl Into<SharedString>,
    look: Look,
    on_pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Radio {
    let t = look.theme;
    let row = Radio::new(("entry", at))
        .checked(chosen)
        .accessibility_label(spoken)
        .set_position(at + 1, count)
        .on_change(move |_, _, window, cx| on_pick(&at, window, cx));
    place(row, chosen, look)
        .min_h(CONTROL_HEIGHT_SMALL)
        .py(SPACE_2)
        .line_height(relative(1.35))
        .when(chosen, |row| row.bg(t.accent_soft))
}

/// What a row of the navigation and a row of a list have in common.
pub fn place<E>(row: E, here: bool, look: Look) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement + FluentBuilder,
{
    let t = look.theme;
    row.relative()
        .flex()
        .items_center()
        .justify_start()
        .gap(SPACE_3)
        .px(SPACE_3)
        .rounded(RADIUS_CONTROL)
        .cursor_pointer()
        // Opaque: the ring is painted under the row and must not show through.
        .focus_visible(move |s| {
            let s = s.shadow(ring(look));
            if here { s } else { s.bg(t.surface) }
        })
        .when(!here, |row| {
            row.hover(move |s| s.bg(t.border.opacity(0.55)))
                .active(move |s| s.bg(t.border))
        })
        // The place is also marked by a line, not by colour alone.
        .when(here, |row| {
            row.font_weight(FontWeight::MEDIUM).child(
                div()
                    .absolute()
                    .left_0()
                    .top(relative(0.25))
                    .h(relative(0.5))
                    .w(px(3.))
                    .rounded(RADIUS_PILL)
                    .bg(t.accent),
            )
        })
}

/// A line of settings: what it is on the left, the control on the right.
pub fn setting(control: Div, hint: Option<&'static str>, look: Look) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(SPACE_1)
        .pb(SPACE_4)
        .border_b_1()
        .border_color(look.theme.border)
        .child(
            control
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x(SPACE_5),
        )
        .children(hint.map(|hint| note("hint", hint, look)))
}

/// A few words that appear when the pointer rests on something.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    struct Tip(SharedString);
    impl Render for Tip {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = Look::of(cx).theme;
            Tooltip::new("tip")
                .px(SPACE_3)
                .py(SPACE_1)
                .rounded(RADIUS_CONTROL)
                .bg(t.text)
                .text_color(t.background)
                .font_family(FONT)
                .text_size(TEXT_UI)
                .child(self.0.clone())
        }
    }
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// A text or a draft with the work on it: next to each other when the window has
/// room, otherwise one under the other.
pub fn beside(
    id: &'static str,
    (first, second): (&ScrollHandle, &ScrollHandle),
    left: Div,
    right: Option<Div>,
    look: Look,
    window: &Window,
) -> Div {
    let right = match right {
        Some(right) if !below(WIDE, window) => right,
        right => {
            return scroll(id, first, look, centred(left.children(right)));
        }
    };
    let half = |side: Div| side.w_full().p(SPACE_6).flex().flex_col().gap(SPACE_4);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(scroll(id, first, look, half(left)).h_full())
        .child(
            scroll("beside", second, look, half(right))
                .h_full()
                .border_l_1()
                .border_color(look.theme.border)
                .bg(look.theme.surface),
        )
}

/// The same column in the middle, for a screen without navigation.
pub fn centred(content: Div) -> Div {
    content
        .w_full()
        .max_w(COLUMN_PADDED)
        .mx_auto()
        .px(SPACE_5)
        .py(SPACE_6)
        .flex()
        .flex_col()
        .gap(SPACE_4)
}

/// The bar at the bottom of a lesson or a practice: what is going on, and what
/// to do next.
pub fn bottom_bar(tint: Hsla, message: Div, buttons: Vec<AnyElement>, look: Look) -> Div {
    div()
        .flex_none()
        .border_t_1()
        .border_color(look.theme.border)
        .bg(tint)
        .child(bar_row(message, buttons).p(SPACE_5))
}

/// The same bar below two parts next to each other: it goes from edge to edge
/// like they do.
pub fn wide_bar(tint: Hsla, message: Div, buttons: Vec<AnyElement>, look: Look) -> Div {
    div()
        .flex_none()
        .border_t_1()
        .border_color(look.theme.border)
        .bg(tint)
        .child(
            bar_row(message, buttons)
                .max_w_full()
                .px(SPACE_6)
                .py(SPACE_4),
        )
}

/// What the bar holds. The buttons go below the message when there is no room.
pub fn bar_row(message: Div, buttons: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap(SPACE_4)
        .w_full()
        .max_w(COLUMN_PADDED)
        .mx_auto()
        .child(message.flex_1().min_w(px(200.)))
        .children(buttons)
}

/// One question with its options.
pub struct Question<'a> {
    pub at: usize,
    pub stem: &'a str,
    pub options: &'a [String],
    pub picked: Option<usize>,
    /// The learner can still change the pick.
    pub open: bool,
    /// Once checked: if the pick was right, and the right option.
    pub verdict: Option<(bool, usize)>,
    /// Shows the number keys that pick an option.
    pub numbered: bool,
}

pub fn options(
    question: &Question,
    look: Look,
    on_pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> RadioGroup {
    let t = look.theme;
    let on_pick = Rc::new(on_pick);
    let count = question.options.len();
    let rows = question.options.iter().enumerate().map(|(at, option)| {
        let chosen = question.picked == Some(at);
        // Once checked: the right option is marked, and so is a wrong choice.
        let mark = question.verdict.and_then(|(right, expected)| {
            if (chosen && right) || (!right && at == expected) {
                Some((Icon::Check, t.success, t.success_soft))
            } else if chosen {
                Some((Icon::Cross, t.danger, t.danger_soft))
            } else {
                None
            }
        });
        let (edge, fill) = match mark {
            Some((_, edge, fill)) => (edge, fill),
            None if chosen => (t.accent_text, t.accent_soft),
            None => (t.control, t.surface),
        };
        let on_pick = Rc::clone(&on_pick);
        Radio::new(("option", at))
            .checked(chosen)
            .disabled(!question.open)
            .accessibility_label(option.clone())
            .set_position(at + 1, count)
            .on_change(move |_, _, window, cx| on_pick(&at, window, cx))
            .flex()
            .items_center()
            .gap(SPACE_4)
            .min_h(CONTROL_HEIGHT)
            .px(SPACE_4)
            .py(SPACE_2)
            .rounded(RADIUS_CONTROL)
            .border_1()
            .border_color(edge)
            .bg(fill)
            .focus_visible(move |s| s.shadow(ring(look)))
            .when(question.open, |row| {
                row.cursor_pointer().when(!chosen, |row| {
                    row.hover(move |s| s.bg(t.sunken))
                        .active(move |s| s.bg(t.border))
                })
            })
            .when(question.numbered, |row| {
                row.child(
                    div()
                        .flex_none()
                        .w(SPACE_4)
                        .text_size(TEXT_UI)
                        .text_color(t.text_muted)
                        .child((at + 1).to_string()),
                )
            })
            .child(div().flex_1().min_w_0().child(option.clone()))
            .children(mark.map(|(sign, colour, _)| icon(sign, px(24.), colour)))
    });
    RadioGroup::new(("options", question.at))
        .aria_label(question.stem.to_owned())
        .flex()
        .flex_col()
        .gap(SPACE_3)
        .children(rows)
}

/// A few short answers in one bar, one of them in use.
pub fn choice<T: std::marker::Copy + PartialEq + 'static>(
    label: &'static str,
    choices: &[(T, &'static str)],
    current: T,
    look: Look,
    on_pick: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> Div {
    let t = look.theme;
    let on_pick = Rc::new(on_pick);
    let count = choices.len();
    let rows = choices.iter().enumerate().map(|(at, &(value, name))| {
        let chosen = value == current;
        let on_pick = Rc::clone(&on_pick);
        Radio::new(("choice", at))
            .checked(chosen)
            .accessibility_label(name)
            .set_position(at + 1, count)
            .on_change(move |_, _, window, cx| on_pick(&value, window, cx))
            .flex()
            .items_center()
            .min_h(CONTROL_HEIGHT_SMALL - rems(0.375))
            .px(SPACE_3)
            .rounded(RADIUS_CONTROL - px(2.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(ring(look)))
            .when(chosen, |row| {
                row.bg(t.surface)
                    .border_color(t.control)
                    .font_weight(FontWeight::MEDIUM)
            })
            .when(!chosen, |row| {
                row.text_color(t.text_muted)
                    .hover(move |s| s.bg(t.border.opacity(0.55)).text_color(t.text))
                    .active(move |s| s.bg(t.border))
            })
            .child(name)
    });
    labelled(label, look).child(
        RadioGroup::new(label)
            .axis(Axis::Horizontal)
            .aria_label(label)
            // One control with parts, no wider than they need.
            .self_start()
            .max_w_full()
            .flex()
            .flex_wrap()
            .gap(px(2.))
            .p(px(2.))
            .rounded(RADIUS_CONTROL)
            .bg(t.sunken)
            .border_1()
            .border_color(t.border)
            .children(rows),
    )
}

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, look: Look) -> Button {
    let label = label.into();
    Button::new(id)
        .accessibility_label(label.clone())
        .flex_none()
        .rounded(RADIUS_CONTROL)
        .border_1()
        .cursor_pointer()
        .focus_visible(move |s| s.shadow(ring(look)))
        .styles(|s| s.disabled(|s| s.opacity(0.45).cursor_default()))
        .child(label)
}

/// The one main action of a screen.
pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>, look: Look) -> Button {
    let t = look.theme;
    button(id, label, look)
        .h(CONTROL_HEIGHT)
        .px(SPACE_5)
        .bg(t.accent)
        .border_color(t.accent)
        .text_color(t.on_accent)
        .font_weight(FontWeight::SEMIBOLD)
        .hover(move |s| s.bg(t.accent_hover))
        .active(move |s| s.bg(t.accent_pressed))
}

/// Any other action.
pub fn quiet(id: impl Into<ElementId>, label: impl Into<SharedString>, look: Look) -> Button {
    let t = look.theme;
    button(id, label, look)
        .h(CONTROL_HEIGHT_SMALL)
        .px(SPACE_4)
        .border_color(transparent_black())
        .text_size(TEXT_UI)
        .text_color(t.text_muted)
        .hover(move |s| s.bg(t.sunken).text_color(t.text))
        .active(move |s| s.bg(t.border))
        // Opaque: the ring is painted under the button and must not show through.
        .focus_visible(move |s| s.shadow(ring(look)).bg(t.sunken).text_color(t.text))
}

/// A plain button with an edge: a second action, a suggestion, a word to pick.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, look: Look) -> Button {
    let t = look.theme;
    button(id, label, look)
        .min_h(CONTROL_HEIGHT_SMALL)
        .px(SPACE_4)
        .bg(t.surface)
        .border_color(t.control)
        .text_color(t.text)
        .hover(move |s| s.bg(t.sunken))
        .active(move |s| s.bg(t.border))
}

/// A page that scrolls when it has to. The bar shows that there is more, and a
/// control reached with the keyboard is scrolled into view.
pub fn scroll(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    look: Look,
    content: impl IntoElement,
) -> Div {
    let t = look.theme;
    let frame = div().relative().flex_1().min_w_0().min_h_0();
    Scrollbar::bind_scroll_parent(frame, Rc::new(handle.clone()), ScrollbarAxis::Vertical)
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(content),
        )
        .child(
            Scrollbar::vertical(handle)
                .mode(ScrollbarMode::Always)
                .styles(|s| {
                    s.thumb(|s| s.bg(t.control).width(px(8.)).inset(px(4.)).radius(px(4.)))
                        .track(|s| s.width(SPACE_4))
                }),
        )
}

#[derive(Clone, Copy)]
pub enum Icon {
    Check,
    Cross,
    Dash,
    Home,
    Book,
    Pencil,
    Bars,
    Sliders,
    Bubble,
    Play,
    Stop,
}

/// Drawn, not typed: the font has none of these signs.
pub fn icon(icon: Icon, size: Pixels, colour: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let at = |x: f32, y: f32| bounds.origin + point(size * x, size * y);
            let lines: &[&[(f32, f32)]] = match icon {
                Icon::Check => &[&[(0.2, 0.54), (0.42, 0.76), (0.82, 0.28)]],
                Icon::Cross => &[&[(0.24, 0.24), (0.76, 0.76)], &[(0.76, 0.24), (0.24, 0.76)]],
                Icon::Dash => &[&[(0.22, 0.5), (0.78, 0.5)]],
                Icon::Home => &[
                    &[(0.1, 0.5), (0.5, 0.14), (0.9, 0.5)],
                    &[(0.22, 0.42), (0.22, 0.86), (0.78, 0.86), (0.78, 0.42)],
                ],
                Icon::Book => &[
                    &[
                        (0.5, 0.28),
                        (0.36, 0.18),
                        (0.1, 0.18),
                        (0.1, 0.74),
                        (0.36, 0.74),
                        (0.5, 0.84),
                    ],
                    &[
                        (0.5, 0.28),
                        (0.64, 0.18),
                        (0.9, 0.18),
                        (0.9, 0.74),
                        (0.64, 0.74),
                        (0.5, 0.84),
                    ],
                    &[(0.5, 0.28), (0.5, 0.84)],
                ],
                Icon::Pencil => &[
                    &[
                        (0.14, 0.86),
                        (0.2, 0.62),
                        (0.68, 0.14),
                        (0.86, 0.32),
                        (0.38, 0.8),
                        (0.14, 0.86),
                    ],
                    &[(0.56, 0.26), (0.74, 0.44)],
                ],
                Icon::Bars => &[
                    &[(0.2, 0.86), (0.2, 0.58)],
                    &[(0.5, 0.86), (0.5, 0.36)],
                    &[(0.8, 0.86), (0.8, 0.14)],
                ],
                Icon::Sliders => &[
                    &[(0.12, 0.26), (0.88, 0.26)],
                    &[(0.66, 0.15), (0.66, 0.37)],
                    &[(0.12, 0.5), (0.88, 0.5)],
                    &[(0.34, 0.39), (0.34, 0.61)],
                    &[(0.12, 0.74), (0.88, 0.74)],
                    &[(0.58, 0.63), (0.58, 0.85)],
                ],
                Icon::Bubble => &[&[
                    (0.12, 0.18),
                    (0.88, 0.18),
                    (0.88, 0.68),
                    (0.48, 0.68),
                    (0.28, 0.86),
                    (0.28, 0.68),
                    (0.12, 0.68),
                    (0.12, 0.18),
                ]],
                Icon::Play => &[&[
                    (0.28, 0.16),
                    (0.82, 0.5),
                    (0.28, 0.84),
                    (0.28, 0.16),
                    (0.4, 0.236),
                ]],
                Icon::Stop => &[&[
                    (0.24, 0.24),
                    (0.76, 0.24),
                    (0.76, 0.76),
                    (0.24, 0.76),
                    (0.24, 0.24),
                    (0.36, 0.24),
                ]],
            };
            for line in lines {
                let mut path = PathBuilder::stroke(size * 0.1);
                for (step, &(x, y)) in line.iter().enumerate() {
                    if step == 0 {
                        path.move_to(at(x, y));
                    } else {
                        path.line_to(at(x, y));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour);
                }
            }
        },
    )
    .size(size)
    .flex_none()
}

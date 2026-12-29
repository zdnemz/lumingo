//! Lumi, the lantern. The light says how much the learner has practised. It is
//! never a level of English and never goes down.

use app_core::api::RankView;
use gpui_kit::base::Button;
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, BorderStyle, Bounds, BoxShadow, PathBuilder, Pixels,
    Point, Window, bounds, canvas, div, ease_out_quint, point, px, quad, size,
};

use crate::tokens::*;
use crate::ui::{Look, title};

/// Width and height of the drawing below, in its own units.
const WIDTH: f32 = 200.;
const HEIGHT: f32 = 220.;

/// 0 to 1. The square root makes the first lessons show: they are when a
/// learner most needs to see that something happened.
pub fn light(rank: RankView) -> f32 {
    let steps = f32::from(rank.rank.clamp(1, 6) - 1) + f32::from(rank.progress_percent) / 100.;
    (steps / 6.).clamp(0., 1.).sqrt()
}

/// The end of a lesson or a practice: Lumi takes in the new light, and there is
/// one way on.
pub fn finished(
    head: &'static str,
    lines: Vec<AnyElement>,
    (from, to): (f32, f32),
    on: Button,
    look: Look,
) -> impl IntoElement {
    div()
        .id("done")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(
            div()
                .min_h_full()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(SPACE_5)
                .p(SPACE_6)
                .child(lumi(px(200.), from, to, look))
                .child(title(head))
                .child(
                    div()
                        .w_full()
                        .max_w(px(520.))
                        .flex()
                        .flex_col()
                        .gap(SPACE_4)
                        .children(lines),
                )
                .child(on),
        )
}

/// The lantern, brightening from one light to another when they differ.
pub fn lumi(width: Pixels, from: f32, to: f32, look: Look) -> impl IntoElement {
    let theme = look.theme;
    let frame = div()
        .relative()
        .flex_none()
        .w(width)
        .h(width * (HEIGHT / WIDTH));
    frame.with_animation(
        (
            "lumi",
            u64::from(from.to_bits()) << 32 | u64::from(to.to_bits()),
        ),
        Animation::new(GLOW).with_easing(ease_out_quint()),
        move |frame, done| {
            let light = from + (to - from) * done;
            frame
                .child(
                    div()
                        .absolute()
                        .left(width * 0.35)
                        .top(width * 0.55)
                        .size(width * 0.3)
                        .rounded_full()
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(0.), theme.accent.opacity(0.55 * light))
                                .blur_radius(width * 0.3)
                                .spread_radius(width * 0.2 * light),
                        ]),
                )
                .child(
                    canvas(
                        |_, _, _| {},
                        move |area, (), window, cx| paint(area, light, &theme, window, cx),
                    )
                    .absolute()
                    .size_full(),
                )
        },
    )
}

fn paint(area: Bounds<Pixels>, light: f32, t: &Theme, window: &mut Window, _: &mut App) {
    let unit = area.size.width / WIDTH;
    let at = |x: f32, y: f32| -> Point<Pixels> { area.origin + point(unit * x, unit * y) };
    let rect = |x: f32, y: f32, w: f32, h: f32| bounds(at(x, y), size(unit * w, unit * h));
    let ink = t.text;
    let block = |x, y, w, h, r: f32| {
        quad(
            rect(x, y, w, h),
            unit * r,
            ink,
            px(0.),
            ink,
            BorderStyle::default(),
        )
    };

    let mut handle = PathBuilder::stroke(unit * 7.);
    handle.move_to(at(72., 46.));
    handle.cubic_bezier_to(at(128., 46.), at(72., 2.), at(128., 2.));
    let mut roof = PathBuilder::fill();
    roof.move_to(at(72., 52.));
    roof.line_to(at(128., 52.));
    roof.line_to(at(150., 82.));
    roof.line_to(at(50., 82.));
    roof.close();
    for path in [handle, roof] {
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    }
    window.paint_quad(block(62., 42., 76., 14., 7.));
    window.paint_quad(quad(
        rect(44., 78., 112., 116.),
        unit * 24.,
        t.surface.blend(t.accent.opacity(0.08 + 0.4 * light)),
        unit * 7.,
        ink,
        BorderStyle::default(),
    ));
    window.paint_quad(block(34., 188., 132., 18., 9.));

    // The flame is Lumi: it stands on the base and grows with the light.
    let grow = 0.72 + 0.28 * light;
    let flame = |x: f32, y: f32| at(100. + x * grow, 180. + y * grow);
    let mut body = PathBuilder::fill();
    body.move_to(flame(4., -88.));
    body.cubic_bezier_to(flame(36., -30.), flame(8., -66.), flame(36., -56.));
    body.cubic_bezier_to(flame(0., 0.), flame(36., -10.), flame(20., 0.));
    body.cubic_bezier_to(flame(-36., -32.), flame(-20., 0.), flame(-36., -12.));
    body.cubic_bezier_to(flame(4., -88.), flame(-36., -56.), flame(-6., -62.));
    body.close();
    if let Ok(body) = body.build() {
        window.paint_path(body, t.accent);
    }
    for x in [-15., 8.] {
        window.paint_quad(quad(
            bounds(flame(x, -36.), size(unit * 7. * grow, unit * 9. * grow)),
            unit * 4.,
            t.on_accent,
            px(0.),
            t.on_accent,
            BorderStyle::default(),
        ));
    }
    let mut smile = PathBuilder::stroke(unit * 3. * grow);
    smile.move_to(flame(-7., -19.));
    smile.curve_to(flame(7., -19.), flame(0., -11.));
    if let Ok(smile) = smile.build() {
        window.paint_path(smile, t.on_accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_grows_with_practice_and_stays_in_range() {
        let of = |rank, progress_percent| {
            light(RankView {
                rank,
                progress_percent,
                next_threshold: None,
            })
        };
        assert_eq!(of(1, 0), 0.);
        assert!(of(1, 5) > 0.05, "one short lesson can be seen");
        assert!(of(1, 5) < of(1, 90) && of(1, 90) < of(2, 0) && of(5, 99) < of(6, 100));
        assert_eq!(of(6, 100), 1.);
    }
}

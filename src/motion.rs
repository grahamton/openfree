//! Small movements in the main window that answer something the user did. All
//! of them end by themselves, and none show when "Animation effects" is off in
//! Windows.

use crate::terrain::{GRAIN, chance};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

/// How long a new row takes to land.
const ARRIVE: Duration = Duration::from_millis(700);
/// How long the grain takes to cross changed text.
const SWEEP: Duration = Duration::from_millis(550);
/// How long the grain flies off the Copy button.
const BURST: Duration = Duration::from_millis(500);

/// A slide that goes a little too far and settles.
pub const SLIDE: SpringConfig = SpringConfig::new(420.0, 30.0, 1.0);

/// Something that happened just now. An animation is drawn only while it is
/// fresh, so it can't play again when its page is opened later.
#[derive(Clone, Copy)]
pub struct Moment(Instant);

impl Moment {
    pub fn now() -> Self {
        Self(Instant::now())
    }

    pub fn is_within(self, duration: Duration) -> bool {
        self.0.elapsed() < duration
    }

    /// Different for every moment, so that a new one starts from the beginning.
    fn id(self, name: &'static str) -> ElementId {
        static FIRST: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
        let id = self.0.saturating_duration_since(*FIRST).as_nanos() as u64;
        ElementId::NamedInteger(name.into(), id)
    }
}

/// Drops the content of a new row into place, under a light that fades.
pub fn arrive(row: Div, since: Moment, cx: &App) -> AnyElement {
    if !since.is_within(ARRIVE) {
        return row.into_any_element();
    }
    let light = cx.theme().primary;
    row.relative()
        .with_animation(since.id("arrive"), Animation::new(ARRIVE), move |row, t| {
            let left = (1.0 - t).powi(3);
            let up = 14.0 * left;
            row.top(px(-up)).opacity(1.0 - left).child(
                div()
                    .absolute()
                    // Out to the edges of the row, over its padding, and still
                    // while the text moves.
                    .top(px(up - 8.0))
                    .bottom(px(-up - 8.0))
                    .left(px(-12.0))
                    .right(px(-12.0))
                    .rounded(px(7.0))
                    .bg(light.opacity(0.3 * (1.0 - t))),
            )
        })
        .into_any_element()
}

/// Uncovers changed text from left to right, behind a band of grain.
pub fn sweep(since: Moment, cx: &App) -> Option<AnyElement> {
    if !since.is_within(SWEEP) || cx.reduce_motion() {
        return None;
    }
    let (ground, grain) = (cx.theme().popover, cx.theme().primary);
    Some(
        div()
            .absolute()
            .inset_0()
            .with_animation(since.id("sweep"), Animation::new(SWEEP), move |cover, t| {
                cover.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_sweep(bounds, t, ground, grain, window),
                    )
                    .size_full(),
                )
            })
            .into_any_element(),
    )
}

/// How wide the band of grain is, and how far apart its dots are.
const BAND: f32 = 120.0;
const GRID: f32 = 6.0;

fn paint_sweep(bounds: Bounds<Pixels>, t: f32, ground: Hsla, grain: Hsla, window: &mut Window) {
    let (width, height) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    // The band starts and ends outside the text.
    let front = -BAND / 2.0 + (width + BAND) * t;
    let covered = front.clamp(0.0, width);
    if covered < width {
        let origin = bounds.origin + point(px(covered), px(0.0));
        let size = size(px(width - covered), bounds.size.height);
        window.paint_quad(fill(Bounds::new(origin, size), ground));
    }
    let first = ((front - BAND / 2.0) / GRID).max(0.0) as usize;
    let last = ((front + BAND / 2.0).min(width - GRAIN) / GRID).max(0.0) as usize;
    for column in first..=last {
        let x = column as f32 * GRID;
        let near = 1.0 - ((x - front).abs() / (BAND / 2.0)).min(1.0);
        for row in 0..(height / GRID) as usize {
            if chance(column, row, 5) < near * 0.6 {
                let origin = bounds.origin + point(px(x), px(row as f32 * GRID));
                window.paint_quad(fill(
                    Bounds::new(origin, size(px(GRAIN), px(GRAIN))),
                    grain.opacity(near * 0.7),
                ));
            }
        }
    }
}

/// Grain that flies off the capsule it is laid over.
pub fn burst(since: Moment, cx: &App) -> Option<AnyElement> {
    if !since.is_within(BURST) || cx.reduce_motion() {
        return None;
    }
    let grain = cx.theme().primary;
    Some(
        div()
            .absolute()
            .inset_0()
            .with_animation(since.id("burst"), Animation::new(BURST), move |cover, t| {
                cover.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            for (x, y, side) in sparks(bounds.size, t) {
                                let origin = bounds.center() + point(px(x), px(y));
                                window.paint_quad(fill(
                                    Bounds::new(origin, size(px(side), px(side))),
                                    grain.opacity(1.0 - t * t),
                                ));
                            }
                        },
                    )
                    .size_full(),
                )
            })
            .into_any_element(),
    )
}

const SPARKS: usize = 28;

/// Where the grain is, from the center of the capsule, and how large.
fn sparks(capsule: Size<Pixels>, t: f32) -> impl Iterator<Item = (f32, f32, f32)> {
    let (half, radius) = (capsule.width.as_f32() / 2.0, capsule.height.as_f32() / 2.0);
    let gone = 1.0 - (1.0 - t).powi(3);
    (0..SPARKS).map(move |i| {
        let angle = (i as f32 + chance(i, 1, 9)) / SPARKS as f32 * TAU;
        let flight = gone * (10.0 + 24.0 * chance(i, 2, 9));
        let (x, y) = (angle.cos(), angle.sin());
        let side = if chance(i, 3, 9) < 0.35 { 3.0 } else { GRAIN };
        (
            x * (half + flight) - side / 2.0,
            y * (radius + flight) - side / 2.0,
            side,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::sparks;
    use gpui_kit::{px, size};

    #[test]
    fn a_burst_starts_at_the_button_and_leaves_it() {
        let button = size(px(88.0), px(28.0));
        let reach = |t| {
            sparks(button, t)
                .map(|(x, y, _)| x.hypot(y))
                .fold(0.0, f32::max)
        };
        assert!(reach(0.0) < 48.0);
        assert!(reach(1.0) > 60.0);
        assert!(reach(1.0) < 48.0 + 34.0);
    }
}

//! Stippled Terrain: the drawn ridges in the pill, above the cleanup dock and
//! on the empty page. GPUI clips to rectangles only, so every line and dot here
//! is worked out to stay inside the capsule it is drawn in.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{prelude::FluentBuilder as _, *};
use std::f32::consts::PI;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Ridges that rise with the loudness, from 0 to 1.
    Voice(f32),
    /// Even waves, for work that is going on.
    Laminar,
    /// One flat line.
    Horizon,
    /// A line along the top and one along the bottom.
    Rails,
    /// A faint line near the bottom.
    Quiet,
    /// A square wave along the top.
    Fault,
}

impl Shape {
    pub fn moves(self) -> bool {
        matches!(self, Self::Voice(_) | Self::Laminar | Self::Quiet)
    }
}

/// The sides of a grain dot.
const GRAIN: f32 = 2.0;
/// How far apart the points of a ridge are.
const STEP: f32 = 3.0;

/// A capsule lying on its side, measured from its top left corner.
#[derive(Clone, Copy)]
struct Capsule {
    width: f32,
    height: f32,
}

impl Capsule {
    /// The top and bottom of the capsule at `x`.
    fn edges(self, x: f32) -> (f32, f32) {
        let radius = self.height / 2.0;
        let into_cap = (radius - x)
            .max(x - (self.width - radius))
            .clamp(0.0, radius);
        let half = (radius * radius - into_cap * into_cap).sqrt();
        (radius - half, radius + half)
    }

    /// How far in from either end a level line at `y` starts.
    fn inset(self, y: f32) -> f32 {
        let radius = self.height / 2.0;
        let off_center = (y - radius).abs().min(radius);
        radius - (radius * radius - off_center * off_center).sqrt()
    }

    fn holds(self, x: f32, y: f32, width: f32, height: f32) -> bool {
        [x, x + width].into_iter().all(|x| {
            let (top, bottom) = self.edges(x);
            (0.0..=self.width).contains(&x) && y >= top && y + height <= bottom
        })
    }
}

/// The points of ridge `layer`, counted from the back.
fn ridge(
    capsule: Capsule,
    layer: usize,
    layers: usize,
    shape: Shape,
    time: f32,
) -> Vec<(f32, f32)> {
    let l = layer as f32;
    let depth = l / (layers - 1) as f32;
    let base = capsule.height * (0.34 + 0.57 * depth);
    let room = base - capsule.height * 0.06;
    let start = capsule.inset(base) + 1.0;
    let end = capsule.width - start;
    let count = ((end - start) / STEP).ceil() as usize;
    (0..=count)
        .map(|i| {
            let x = (start + i as f32 * STEP).min(end);
            let along = x / capsule.width;
            let swell = (along * PI).sin().max(0.0).powf(1.8);
            // The waves are as long as in a pill, however wide the capsule is.
            let across = x / 336.0;
            let rise = match shape {
                Shape::Voice(loudness) => {
                    let rough = ((across * 24.0 - time * 6.4 + l * 1.4).sin() * 0.55
                        + (across * 53.0 + time * 9.8 + l * 2.1).sin() * 0.30
                        + (across * 97.0 - time * 14.0 + l * 0.7).sin() * 0.22)
                        .abs();
                    capsule.height * (0.07 + loudness * 0.5) * rough * (0.68 + 0.48 * depth)
                }
                _ => {
                    capsule.height
                        * 0.13
                        * (0.5 + 0.5 * (across * 14.0 - time * 8.0 + l * 0.65).sin())
                }
            };
            // A loud peak flattens out below the top edge instead of crossing it.
            let rise = room * (1.0 - (-swell * rise / room).exp());
            let (top, bottom) = capsule.edges(x);
            (x, (base - rise).clamp(top, bottom))
        })
        .collect()
}

/// Whether a dot shows, the same every time for the same numbers.
fn chance(a: usize, b: usize, c: usize) -> f32 {
    let mixed = (a as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((b as u32).wrapping_mul(668_265_263))
        .wrapping_add((c as u32).wrapping_mul(2_147_483_647));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    ((mixed ^ (mixed >> 16)) & 0xFFFF) as f32 / 65_536.0
}

/// Fills its parent, which has to be a capsule. `time` is in seconds, and 0 for
/// a drawing that holds still.
pub fn terrain(shape: Shape, layers: usize, time: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| paint(bounds, shape, layers, time, window, cx),
    )
    .size_full()
}

fn paint(
    bounds: Bounds<Pixels>,
    shape: Shape,
    layers: usize,
    time: f32,
    window: &mut Window,
    cx: &App,
) {
    let theme = cx.theme();
    let (ground, line, faint) = (theme.background, theme.primary, theme.muted_foreground);
    let capsule = Capsule {
        width: bounds.size.width.as_f32(),
        height: bounds.size.height.as_f32(),
    };
    let (width, height) = (capsule.width, capsule.height);
    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
    // On whole screen pixels, so that equal lines look equal at any scaling.
    let scale = window.scale_factor();
    let snap = |length: Pixels| px((length.as_f32() * scale).round() / scale);
    let bar = |window: &mut Window, x: f32, y: f32, w: f32, h: f32, color: Hsla| {
        let start = at((x, y));
        let start = point(snap(start.x), snap(start.y));
        window.paint_quad(fill(
            Bounds::new(start, size(snap(px(w)), snap(px(h)))),
            color,
        ));
    };
    let stroke = |window: &mut Window, points: &[(f32, f32)], width: f32, color: Hsla| {
        let mut path = PathBuilder::stroke(px(width));
        path.add_polygon(&points.iter().copied().map(at).collect::<Vec<_>>(), false);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    match shape {
        Shape::Voice(_) | Shape::Laminar => {
            let flicker = (time * 14.0) as usize;
            for layer in 0..layers {
                let depth = layer as f32 / (layers - 1) as f32;
                let points = ridge(capsule, layer, layers, shape, time);
                // The ground under a ridge hides the ones behind it.
                let ground_below = points
                    .iter()
                    .copied()
                    .chain(points.iter().rev().map(|(x, _)| (*x, capsule.edges(*x).1)))
                    .map(at)
                    .collect::<Vec<_>>();
                let mut path = PathBuilder::fill();
                path.add_polygon(&ground_below, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, ground);
                }
                let grain = line.opacity(0.22 + 0.24 * depth);
                for (i, (x, y)) in points.iter().copied().enumerate().step_by(2) {
                    let mut dot = |below: f32| {
                        if capsule.holds(x, y + below, GRAIN, GRAIN) {
                            bar(window, x, y + below, GRAIN, GRAIN, grain);
                        }
                    };
                    if chance(i, layer, flicker) < 0.55 {
                        dot(2.0);
                    }
                    if height > 40.0 && chance(i + 3, layer + 7, flicker) < 0.28 {
                        dot(5.0);
                    }
                }
                let weight = if layer == layers - 1 { 1.5 } else { 1.0 };
                stroke(window, &points, weight, line.opacity(0.42 + 0.58 * depth));
            }
        }
        Shape::Horizon => bar(window, 1.0, height / 2.0 - 0.75, width - 2.0, 1.5, line),
        Shape::Rails => {
            for (y, ticks) in [(9.0, 12.0), (height - 10.0, height - 14.0)] {
                let start = capsule.inset(y).max(capsule.inset(y + 1.0)) + 4.0;
                bar(window, start, y, width - 2.0 * start, 1.0, line);
                let count = ((width - 2.0 * height / 2.0) / 4.0) as usize;
                for i in 0..count {
                    let x = height / 2.0 + i as f32 * 4.0;
                    bar(window, x, ticks, GRAIN, GRAIN, line.opacity(0.28));
                }
            }
        }
        Shape::Quiet => {
            let y = height - 9.0;
            let tremor = if time > 0.0 { 0.6 } else { 0.0 };
            let start = capsule.inset(y + 1.0) + 6.0;
            let count = ((width - 2.0 * start) / 6.0) as usize;
            let points = (0..=count)
                .map(|i| {
                    let x = start + i as f32 * 6.0;
                    (x, y + (x * 0.22 + time * 2.8).sin() * tremor)
                })
                .collect::<Vec<_>>();
            stroke(window, &points, 1.0, faint);
        }
        Shape::Fault => {
            let (high, low, run) = (4.0, 9.0, 10.0);
            let start = capsule.inset(high) + 2.0;
            // An odd number of steps, so both ends are up.
            let count = (((width - 2.0 * start) / run) as usize - 1) | 1;
            let start = (width - count as f32 * run) / 2.0;
            for i in 0..count {
                let x = start + i as f32 * run;
                let y = if i % 2 == 0 { high } else { low };
                // A little long, so that rounding leaves no gap at the corner.
                bar(
                    window,
                    x,
                    y,
                    run + if i + 1 < count { 1.5 } else { 0.0 },
                    1.5,
                    line,
                );
                if i > 0 {
                    bar(window, x, high, 1.5, low - high + 1.5, line);
                }
            }
        }
    }
}

/// A small capsule of moving terrain. It is its own view, so that its frames
/// don't redraw the page around it, and it rests while the window is not in use.
pub struct Strip {
    shape: Shape,
    width: Pixels,
    started: Instant,
}

impl Strip {
    pub fn new(shape: Shape, width: Pixels) -> Self {
        Self {
            shape,
            width,
            started: Instant::now(),
        }
    }
}

impl Render for Strip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moves = !cx.reduce_motion() && window.is_window_active();
        if moves {
            window.request_animation_frame();
        }
        let time = if cx.reduce_motion() {
            0.0
        } else {
            self.started.elapsed().as_secs_f32()
        };
        div()
            .w(self.width)
            .h(px(26.0))
            .rounded_full()
            .border_1()
            .border_color(cx.theme().input)
            .bg(cx.theme().background)
            .when(self.shape == Shape::Laminar, |strip| strip.shadow_md())
            .child(terrain(self.shape, 5, time))
    }
}

#[cfg(test)]
mod tests {
    use super::{Capsule, GRAIN, Shape, ridge};

    const PILL: Capsule = Capsule {
        width: 334.0,
        height: 42.0,
    };

    #[test]
    fn a_level_line_starts_where_the_capsule_does() {
        for y in [4.0, 9.0, 21.0, 33.0, 38.0] {
            let (top, bottom) = PILL.edges(PILL.inset(y) + 0.01);
            assert!(top <= y && y <= bottom, "{y} is outside {top}..{bottom}");
        }
        assert_eq!(PILL.edges(100.0), (0.0, 42.0));
        assert!(!PILL.holds(0.0, 1.0, GRAIN, GRAIN));
        assert!(PILL.holds(100.0, 1.0, GRAIN, GRAIN));
    }

    #[test]
    fn ridges_stay_inside_even_when_shouting() {
        for (capsule, layers) in [
            (PILL, 7),
            (
                Capsule {
                    width: 178.0,
                    height: 24.0,
                },
                5,
            ),
        ] {
            for shape in [Shape::Voice(0.0), Shape::Voice(1.0), Shape::Laminar] {
                for layer in 0..layers {
                    for frame in 0..50 {
                        let points = ridge(capsule, layer, layers, shape, frame as f32 * 0.13);
                        for (x, y) in points {
                            let (top, bottom) = capsule.edges(x);
                            assert!(top + 0.5 <= y && y + 0.5 <= bottom, "{shape:?} {x} {y}");
                        }
                    }
                }
            }
        }
    }
}

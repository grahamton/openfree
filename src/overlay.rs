//! The small pill that shows what dictation is doing. It never takes focus,
//! because the paste has to land in the app the user is working in.

use crate::audio::Level;
use crate::config::{Appearance, log};
use crate::session::apply_appearance;
use crate::system;
use crate::terrain::{Shape, terrain};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::*;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_CAPTION, WS_EX_NOACTIVATE,
    WS_EX_WINDOWEDGE, WS_POPUP,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Listening,
    Working,
    Pasted,
    Copied,
    NothingHeard,
    Failed(SharedString),
}

impl Notice {
    /// How long the notice stays once there is nothing left to wait for.
    pub fn dwell(&self) -> Option<Duration> {
        Some(Duration::from_millis(match self {
            Self::Listening | Self::Working => return None,
            Self::Pasted => 900,
            Self::NothingHeard => 1600,
            Self::Copied => 3500,
            Self::Failed(_) => 5000,
        }))
    }
}

struct Pill {
    notice: Notice,
    level: Level,
    /// The loudness on screen, which glides after the real one.
    loudness: f32,
    started: Instant,
    last_frame: Instant,
}

struct Overlay {
    pill: Entity<Pill>,
    window: Option<AnyWindowHandle>,
    is_opening: bool,
    /// Counts notices, so an old timer can't close a newer one.
    count: usize,
}

impl Global for Overlay {}

pub fn install(level: Level, cx: &mut App) {
    let pill = cx.new(|_| Pill {
        notice: Notice::Working,
        level,
        loudness: 0.0,
        started: Instant::now(),
        last_frame: Instant::now(),
    });
    cx.set_global(Overlay {
        pill,
        window: None,
        is_opening: false,
        count: 0,
    });
}

pub fn show(notice: Notice, appearance: Appearance, cx: &mut App) {
    let dwell = notice.dwell();
    let is_listening = notice == Notice::Listening;
    let overlay = cx.global_mut::<Overlay>();
    overlay.count += 1;
    let count = overlay.count;
    let pill = overlay.pill.clone();
    pill.update(cx, |pill, cx| {
        pill.notice = notice;
        if is_listening {
            pill.loudness = 0.0;
        }
        cx.notify();
    });
    if cx.global::<Overlay>().window.is_none() && !cx.global::<Overlay>().is_opening {
        system::follow_animation_setting(cx);
        if appearance == Appearance::System {
            // Windows may have changed theme while no window was open.
            apply_appearance(appearance, cx);
        }
        open(pill.clone(), cx);
    }
    // Without animation there are no frames, so the loudness is read on a timer.
    if is_listening && cx.reduce_motion() {
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(70))
                    .await;
                let is_current = cx.update(|cx| {
                    let is_current = cx.global::<Overlay>().count == count;
                    if is_current {
                        pill.update(cx, |_, cx| cx.notify());
                    }
                    is_current
                });
                if !is_current {
                    return;
                }
            }
        })
        .detach();
    }
    if let Some(dwell) = dwell {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(dwell).await;
            cx.update(|cx| {
                let overlay = cx.global_mut::<Overlay>();
                if overlay.count == count
                    && let Some(window) = overlay.window.take()
                {
                    _ = window.update(cx, |_, window, _| window.remove_window());
                }
            });
        })
        .detach();
    }
}

/// Takes the pill away, for when it is turned off while it shows.
pub fn hide(cx: &mut App) {
    let overlay = cx.global_mut::<Overlay>();
    overlay.count += 1;
    if let Some(window) = overlay.window.take() {
        _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

fn open(pill: Entity<Pill>, cx: &mut App) {
    // The pill's window is fixed: these are screen positions, not layout.
    let size = size(px(360.0), px(40.0));
    let screen = cx
        .primary_display()
        .map_or(Bounds::default(), |display| display.bounds());
    let origin = point(
        screen.center().x - size.width / 2.0,
        screen.bottom() - size.height - px(72.0),
    );
    cx.global_mut::<Overlay>().is_opening = true;
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin, size })),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        },
        move |window, _| {
            keep_out_of_the_way(window);
            pill
        },
    );
    cx.spawn(async move |cx| {
        let window = window.await;
        cx.update(|cx| {
            let overlay = cx.global_mut::<Overlay>();
            overlay.is_opening = false;
            match window {
                Ok(window) => overlay.window = Some(window.into()),
                Err(error) => log(&format!("overlay: {error}")),
            }
        });
    })
    .detach();
}

/// Clicking the pill must not take the cursor away from the user's app, and
/// only the pill itself may show, not the frame Windows gives its window.
fn keep_out_of_the_way(window: &Window) {
    let Some(window) = system::handle(window) else {
        return;
    };
    unsafe {
        let extended = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let extended = (extended | WS_EX_NOACTIVATE.0 as isize) & !(WS_EX_WINDOWEDGE.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, extended);
        let style = GetWindowLongPtrW(window, GWL_STYLE);
        let style = (style & !(WS_CAPTION.0 as isize)) | WS_POPUP.0 as i32 as isize;
        SetWindowLongPtrW(window, GWL_STYLE, style);
        _ = SetWindowPos(
            window,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    system::hide_outline(window);
}

impl Pill {
    /// Moves the drawn loudness toward the measured one, at the same speed
    /// whatever the frame rate.
    fn follow_voice(&mut self, is_still: bool) -> f32 {
        let heard = self.level.shown();
        let elapsed = self.last_frame.elapsed().as_secs_f32();
        self.last_frame = Instant::now();
        let share = if is_still {
            1.0
        } else {
            1.0 - (-elapsed * 14.0).exp()
        };
        self.loudness += (heard - self.loudness) * share;
        self.loudness
    }
}

impl Render for Pill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_still = cx.reduce_motion();
        let shape = match self.notice {
            Notice::Listening => Shape::Voice(self.follow_voice(is_still)),
            Notice::Working => Shape::Laminar,
            Notice::Pasted => Shape::Horizon,
            Notice::Copied => Shape::Rails,
            Notice::NothingHeard => Shape::Quiet,
            Notice::Failed(_) => Shape::Fault,
        };
        let time = if is_still {
            0.0
        } else {
            self.started.elapsed().as_secs_f32()
        };
        if shape.moves() && !is_still {
            window.request_animation_frame();
        }
        let theme = cx.theme();
        let (icon, text): (Option<IconName>, SharedString) = match &self.notice {
            Notice::Listening => (None, "".into()),
            Notice::Working => (None, "Writing".into()),
            Notice::Pasted => (Some(IconName::Check), "Pasted".into()),
            Notice::Copied => (Some(IconName::Copy), "Copied, press Ctrl+V".into()),
            Notice::NothingHeard => (Some(IconName::Mic), "Nothing heard".into()),
            Notice::Failed(problem) => (Some(IconName::CircleAlert), problem.clone()),
        };
        let is_quiet = self.notice == Notice::NothingHeard;
        // The text makes room for the line above or below it.
        let shift = match shape {
            Shape::Quiet => px(-2.0),
            Shape::Fault => px(6.0),
            _ => px(0.0),
        };
        let width = if shape == Shape::Fault {
            px(352.0)
        } else {
            px(220.0)
        };
        let label = div()
            .flex()
            .items_center()
            .gap_1p5()
            .max_w(width - px(24.0))
            .px_2()
            .mt(shift)
            .bg(theme.background)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(if is_quiet {
                theme.muted_foreground
            } else {
                theme.primary
            })
            .children(icon.map(|icon| Icon::new(icon).xsmall()))
            .child(div().min_w_0().truncate().child(text.clone()));
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .relative()
                    .w(width)
                    .h(px(32.0))
                    .rounded_full()
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.input)
                    .child(terrain(shape, 5, time))
                    .children((!text.is_empty()).then(|| {
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(label)
                    })),
            )
    }
}

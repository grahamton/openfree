//! The small pill that shows what dictation is doing. It never takes focus,
//! because the paste has to land in the app the user is working in.

use crate::audio::Level;
use crate::config::{Appearance, log};
use crate::session::apply_appearance;
use crate::system;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, spinner::Spinner};
use gpui_kit::*;
use std::time::Duration;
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
    /// How long the pill stays once there is nothing left to wait for.
    fn dwell(&self) -> Option<Duration> {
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
    /// Recent loudness, oldest first.
    levels: [f32; 12],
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
        levels: [0.0; 12],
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
            pill.levels = [0.0; 12];
        }
        cx.notify();
    });
    if cx.global::<Overlay>().window.is_none() && !cx.global::<Overlay>().is_opening {
        if appearance == Appearance::System {
            // Windows may have changed theme while no window was open.
            apply_appearance(appearance, cx);
        }
        open(pill.clone(), cx);
    }
    if is_listening {
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(70))
                    .await;
                let is_current = cx.update(|cx| {
                    let is_current = cx.global::<Overlay>().count == count;
                    if is_current {
                        pill.update(cx, |pill, cx| {
                            pill.levels.rotate_left(1);
                            pill.levels[11] = pill.level.get();
                            cx.notify();
                        });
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

fn open(pill: Entity<Pill>, cx: &mut App) {
    // The pill's window is fixed: these are screen positions, not layout.
    let size = size(px(380.0), px(56.0));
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

impl Render for Pill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let icon = |name, color| Icon::new(name).small().text_color(color).into_any_element();
        let (mark, text): (AnyElement, SharedString) = match &self.notice {
            Notice::Listening => (self.render_meter(cx).into_any_element(), "Listening".into()),
            Notice::Working => (Spinner::new().small().into_any_element(), "Writing".into()),
            Notice::Pasted => (icon(IconName::Check, theme.success), "Pasted".into()),
            Notice::Copied => (
                icon(IconName::Copy, theme.foreground),
                "Copied, press Ctrl+V".into(),
            ),
            Notice::NothingHeard => (
                icon(IconName::Mic, theme.muted_foreground),
                "Nothing heard".into(),
            ),
            Notice::Failed(problem) => (icon(IconName::CircleAlert, theme.danger), problem.clone()),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_9()
                    .max_w_full()
                    .px_4()
                    .rounded_full()
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.popover_foreground)
                    .text_sm()
                    .child(mark)
                    .child(div().min_w_0().truncate().child(text)),
            )
    }
}

impl Pill {
    fn render_meter(&self, cx: &App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .h_4()
            .children(self.levels.iter().map(|level| {
                // Speech covers a wide range, so the bars follow its square root.
                let share = (level.sqrt() * 3.0).clamp(0.15, 1.0);
                div()
                    .w_0p5()
                    .h(relative(share))
                    .rounded_full()
                    .bg(cx.theme().foreground)
            }))
    }
}

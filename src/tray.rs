//! The notification-area icon. It shows the same stages as the pill, so the
//! pill can be turned off.

use crate::Request;
use crate::audio::Level;
use crate::config::log;
use crate::dictation::Command;
use crate::overlay::Notice;
use crate::system;
use gpui_kit::{App, Global};
use std::f32::consts::TAU;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

/// How often a moving icon is redrawn.
const FRAME: Duration = Duration::from_millis(80);
const IDLE_TIP: &str = "OpenFree";

struct Tray {
    icon: TrayIcon,
    level: Level,
    /// Counts notices, so an old timer can't change a newer icon.
    count: usize,
    has_problem: bool,
}

impl Global for Tray {}

pub fn install(
    commands: Sender<Command>,
    requests: async_channel::Sender<Request>,
    level: Level,
    cx: &mut App,
) {
    let open = MenuItem::new("Open OpenFree", true, None);
    let paste = MenuItem::new("Copy and paste last dictation", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let (open_id, paste_id, quit_id) = (open.id().clone(), paste.id().clone(), quit.id().clone());
    let menu = Menu::new();
    let built = menu
        .append_items(&[&open, &paste, &PredefinedMenuItem::separator(), &quit])
        .map_err(anyhow::Error::from)
        .and_then(|()| {
            Ok(TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip(IDLE_TIP)
                .with_icon(picture(Face::Idle)?)
                .build()?)
        });
    match built {
        // The icon lives as long as the app does.
        Ok(icon) => cx.set_global(Tray {
            icon,
            level,
            count: 0,
            has_problem: false,
        }),
        Err(error) => log(&format!("tray: {error}")),
    }

    MenuEvent::set_event_handler(Some(std::sync::Arc::new({
        let requests = requests.clone();
        move |event: MenuEvent| {
            if event.id == open_id {
                _ = requests.send_blocking(Request::OpenWorkspace);
            } else if event.id == paste_id {
                _ = commands.send(Command::PasteLast);
            } else if event.id == quit_id {
                _ = requests.send_blocking(Request::Quit);
            }
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            _ = requests.send_blocking(Request::OpenWorkspace);
        }
    }));
}

/// Shows a stage of dictation. A problem stays until the next dictation or
/// until the window opens, because its words are only in the tooltip.
pub fn show(notice: &Notice, cx: &mut App) {
    if !cx.has_global::<Tray>() {
        return;
    }
    if *notice == Notice::Listening {
        system::follow_animation_setting(cx);
    }
    let is_still = cx.reduce_motion();
    let tray = cx.global_mut::<Tray>();
    tray.count += 1;
    tray.has_problem = matches!(notice, Notice::Failed(_));
    let count = tray.count;
    let (face, tip) = match notice {
        Notice::Listening => (Face::Listening(0.0), "OpenFree: listening".into()),
        Notice::Working => (Face::Working(0.0), "OpenFree: writing".into()),
        Notice::Pasted => (Face::Pasted, "OpenFree: pasted".into()),
        Notice::Copied => (Face::Copied, "OpenFree: copied, press Ctrl+V".into()),
        Notice::NothingHeard => (Face::NothingHeard, "OpenFree: nothing heard".into()),
        Notice::Failed(problem) => (Face::Problem, format!("OpenFree: {problem}")),
    };
    tray.put(face, &tip);

    let moves = match face {
        Face::Listening(_) => true,
        Face::Working(_) => !is_still,
        _ => false,
    };
    if moves {
        cx.spawn(async move |cx| {
            let started = Instant::now();
            let mut loudness = 0.0;
            loop {
                cx.background_executor().timer(FRAME).await;
                let is_current = cx.update(|cx| {
                    let tray = cx.global::<Tray>();
                    if tray.count != count {
                        return false;
                    }
                    let face = if matches!(face, Face::Listening(_)) {
                        loudness += (tray.level.shown() - loudness) * 0.7;
                        Face::Listening(loudness)
                    } else {
                        Face::Working(started.elapsed().as_secs_f32())
                    };
                    tray.draw(face);
                    true
                });
                if !is_current {
                    return;
                }
            }
        })
        .detach();
    } else if let Some(dwell) = notice.dwell()
        && face != Face::Problem
    {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(dwell).await;
            cx.update(|cx| {
                let tray = cx.global::<Tray>();
                if tray.count == count {
                    tray.put(Face::Idle, IDLE_TIP);
                }
            });
        })
        .detach();
    }
}

/// Puts the usual icon back once the user has come to look at a problem.
pub fn problem_seen(cx: &mut App) {
    if cx.has_global::<Tray>() {
        let tray = cx.global_mut::<Tray>();
        if std::mem::take(&mut tray.has_problem) {
            tray.put(Face::Idle, IDLE_TIP);
        }
    }
}

impl Tray {
    fn put(&self, face: Face, tip: &str) {
        self.draw(face);
        _ = self.icon.set_tooltip(Some(tip));
    }

    /// Windows refuses a new icon while Explorer restarts. The next one gets
    /// through, so there is nothing to report.
    fn draw(&self, face: Face) {
        if let Ok(icon) = picture(face) {
            _ = self.icon.set_icon(Some(icon));
        }
    }
}

/// What the icon shows. All of them are drawn on the tile of
/// `assets/icon-small.svg`, 16 units wide.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
    /// The ring of the logo.
    Idle,
    /// The ring, with a disc that grows with the loudness, from 0 to 1.
    Listening(f32),
    /// Part of the ring, going round. The time is in seconds.
    Working(f32),
    Pasted,
    Copied,
    /// The ring, dimmed.
    NothingHeard,
    Problem,
}

type Spot = (f32, f32);

const CENTER: Spot = (8.0, 8.0);
const RING: f32 = 4.1;

impl Face {
    /// How far `at` is outside the white shape, less than 0 inside it.
    fn distance(self, at: Spot) -> f32 {
        let from_center = (at.0 - CENTER.0).hypot(at.1 - CENTER.1);
        let ring = |radius: f32, width: f32| (from_center - radius).abs() - width / 2.0;
        match self {
            Self::Idle | Self::NothingHeard => ring(RING, 2.2),
            Self::Listening(loudness) => ring(5.2, 1.3).min(from_center - (1.0 + 2.6 * loudness)),
            Self::Working(time) => {
                let start = time * TAU * 0.9;
                let turn = ((at.1 - CENTER.1).atan2(at.0 - CENTER.0) - start).rem_euclid(TAU);
                let end = TAU * 0.65;
                if turn <= end {
                    ring(RING, 2.2)
                } else {
                    // Round ends.
                    [start, start + end]
                        .map(|angle| {
                            let tip =
                                (CENTER.0 + RING * angle.cos(), CENTER.1 + RING * angle.sin());
                            (at.0 - tip.0).hypot(at.1 - tip.1) - 1.1
                        })
                        .into_iter()
                        .fold(f32::MAX, f32::min)
                }
            }
            Self::Pasted => {
                line(at, (4.2, 8.4), (6.9, 11.0), 2.0).min(line(at, (6.9, 11.0), (11.8, 5.2), 2.0))
            }
            Self::Copied => {
                let front = block(at, (9.5, 9.5), 2.6);
                // A gap keeps the sheet behind apart from the one in front.
                let back = block(at, (6.5, 6.5), 2.6).max(1.1 - front);
                front.min(back)
            }
            Self::Problem => {
                line(at, (8.0, 4.4), (8.0, 8.4), 2.2).min((at.0 - 8.0).hypot(at.1 - 11.6) - 1.2)
            }
        }
    }
}

/// The distance from `at` to a line with round ends.
fn line(at: Spot, from: Spot, to: Spot, width: f32) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (px, py) = (at.0 - from.0, at.1 - from.1);
    let along = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * along).hypot(py - dy * along) - width / 2.0
}

/// The distance from `at` to a square with corners rounded by 1.
fn block(at: Spot, center: Spot, half: f32) -> f32 {
    rounded(at, center, half, 1.0)
}

fn rounded(at: Spot, center: Spot, half: f32, radius: f32) -> f32 {
    let x = (at.0 - center.0).abs() - half + radius;
    let y = (at.1 - center.1).abs() - half + radius;
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - radius
}

/// Draws a face as rows of red, green, blue and alpha, `side` pixels square.
fn pixels(face: Face, side: u32) -> Vec<u8> {
    let scale = side as f32 / 16.0;
    // How much of a pixel lies inside an edge that is this many units away.
    let cover = |distance: f32| (0.5 - distance * scale).clamp(0.0, 1.0);
    let ink = if face == Face::NothingHeard {
        0.45
    } else {
        1.0
    };
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let at = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let tile = rounded(at, CENTER, 8.0, 4.0);
            let edge = cover(tile) * (1.0 - cover(tile + 1.0));
            let white = cover(face.distance(at)) * ink;
            for (ground, outline) in [(10.0, 138.0), (10.0, 138.0), (12.0, 148.0)] {
                let color: f32 = ground + (outline - ground) * edge;
                rgba.push((color + (255.0 - color) * white).round() as u8);
            }
            rgba.push((cover(tile) * 255.0).round() as u8);
        }
    }
    rgba
}

fn picture(face: Face) -> anyhow::Result<Icon> {
    let side = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
    Ok(Icon::from_rgba(pixels(face, side), side, side)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACES: [Face; 8] = [
        Face::Idle,
        Face::Listening(0.0),
        Face::Listening(1.0),
        Face::Working(0.0),
        Face::Pasted,
        Face::Copied,
        Face::NothingHeard,
        Face::Problem,
    ];

    #[test]
    fn every_stage_looks_different() {
        for side in [16, 24, 32] {
            let drawn = FACES.map(|face| pixels(face, side));
            for (i, one) in drawn.iter().enumerate() {
                assert_eq!(one.len(), (side * side * 4) as usize);
                assert!(!drawn[..i].contains(one), "{:?} at {side}", FACES[i]);
            }
        }
    }

    /// Writes the faces side by side to the file in `OPENFREE_TRAY_SHEET`, as a
    /// PAM picture, for the design notes.
    #[test]
    #[ignore = "draws a picture"]
    fn draw_a_sheet() {
        let side = 96;
        let drawn = FACES.map(|face| pixels(face, side));
        let width = side as usize * FACES.len();
        let mut sheet = format!(
            "P7\nWIDTH {width}\nHEIGHT {side}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n"
        )
        .into_bytes();
        for y in 0..side as usize {
            for face in &drawn {
                let row = side as usize * 4;
                sheet.extend(&face[y * row..(y + 1) * row]);
            }
        }
        std::fs::write(std::env::var("OPENFREE_TRAY_SHEET").unwrap(), sheet).unwrap();
    }
}

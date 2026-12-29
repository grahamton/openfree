//! OpenFree: hold a hotkey, talk, and the text lands at your cursor.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod cleanup;
mod config;
mod dictation;
mod engine;
mod history;
mod hotkeys;
mod look;
mod motion;
mod numbers;
mod overlay;
mod paste;
mod session;
mod settings;
mod system;
mod terrain;
mod text;
mod tray;
mod workspace;

use config::{Config, log};
use gpui_kit::*;
use history::History;
use session::Session;
use std::sync::{Arc, Mutex, RwLock};

/// What the tray, a hotkey or a second launch can ask of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    OpenWorkspace,
    Quit,
}

fn main() {
    std::panic::set_hook(Box::new(|panic| log(&format!("panic: {panic}"))));
    let in_background = std::env::args().any(|arg| arg == "--background");
    let (requests, received_requests) = async_channel::unbounded();
    if !system::claim_single_instance(requests.clone()) {
        return;
    }
    system::close_children_on_exit();

    let config = Config::load();
    system::sync_start_on_login(config.start_on_login);
    let history = History::load(config.keep_days);
    let config = Arc::new(RwLock::new(config));
    let last = Arc::new(Mutex::new(history.entries.first().map(|e| e.text.clone())));
    let level = audio::Level::default();
    let (events, received_events) = async_channel::unbounded();
    let commands = dictation::start(
        Arc::clone(&config),
        Arc::clone(&last),
        level.clone(),
        events,
    );

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            look::install(cx);
            system::follow_animation_setting(cx);
            session::apply_appearance(config.read().unwrap().appearance, cx);
            tray::install(commands.clone(), requests.clone(), level.clone(), cx);
            hotkeys::install(commands, requests, &config.read().unwrap(), cx);
            overlay::install(level, cx);
            let session = cx.new(|_| Session::new(config, history, last));

            cx.spawn({
                let session = session.clone();
                async move |cx| {
                    while let Ok(event) = received_events.recv().await {
                        cx.update(|cx| {
                            session.update(cx, |session, cx| session.on_dictation(event, cx));
                        });
                    }
                }
            })
            .detach();

            if !in_background {
                workspace::open(&session, cx);
            }
            cx.spawn(async move |cx| {
                while let Ok(request) = received_requests.recv().await {
                    cx.update(|cx| match request {
                        Request::OpenWorkspace => {
                            tray::problem_seen(cx);
                            workspace::open(&session, cx);
                        }
                        Request::Quit => cx.quit(),
                    });
                }
            })
            .detach();
        });
}

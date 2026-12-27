//! The notification-area icon.

use crate::Request;
use crate::config::log;
use crate::dictation::Command;
use std::sync::mpsc::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

pub fn install(commands: Sender<Command>, requests: async_channel::Sender<Request>) {
    let open = MenuItem::new("Open OpenFree", true, None);
    let paste = MenuItem::new("Copy and paste last dictation", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let (open_id, paste_id, quit_id) = (open.id().clone(), paste.id().clone(), quit.id().clone());
    let menu = Menu::new();
    let built = menu
        .append_items(&[&open, &paste, &PredefinedMenuItem::separator(), &quit])
        .map_err(anyhow::Error::from)
        .and_then(|()| Ok(Icon::from_resource(1, None)?))
        .and_then(|icon| {
            Ok(TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("OpenFree")
                .with_icon(icon)
                .build()?)
        });
    match built {
        // The icon lives as long as the app does.
        Ok(tray) => std::mem::forget(tray),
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

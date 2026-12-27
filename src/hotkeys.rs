//! System-wide shortcuts.

use crate::Request;
use crate::config::Config;
use crate::dictation::Command;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui_kit::{App, Global, Keystroke};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shortcut {
    Hold,
    Toggle,
    PasteLast,
    Workspace,
}

impl Shortcut {
    pub const ALL: [Self; 4] = [Self::Hold, Self::Toggle, Self::PasteLast, Self::Workspace];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hold => "Hold to dictate",
            Self::Toggle => "Start or stop dictating",
            Self::PasteLast => "Paste last dictation",
            Self::Workspace => "Open OpenFree",
        }
    }

    pub fn keys(self, config: &Config) -> &str {
        match self {
            Self::Hold => &config.hold_hotkey,
            Self::Toggle => &config.toggle_hotkey,
            Self::PasteLast => &config.paste_last_hotkey,
            Self::Workspace => &config.workspace_hotkey,
        }
    }

    pub fn set_keys(self, config: &mut Config, keys: String) {
        *match self {
            Self::Hold => &mut config.hold_hotkey,
            Self::Toggle => &mut config.toggle_hotkey,
            Self::PasteLast => &mut config.paste_last_hotkey,
            Self::Workspace => &mut config.workspace_hotkey,
        } = keys;
    }
}

pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    owners: Arc<Mutex<HashMap<u32, Shortcut>>>,
    /// Shortcuts another program already uses, or that can't be read.
    pub unavailable: Vec<Shortcut>,
}

impl Global for Hotkeys {}

/// Must run on the main thread, whose message loop delivers the key presses.
pub fn install(
    commands: Sender<Command>,
    requests: async_channel::Sender<Request>,
    config: &Config,
    cx: &mut App,
) {
    let owners: Arc<Mutex<HashMap<u32, Shortcut>>> = Arc::default();
    GlobalHotKeyEvent::set_event_handler(Some({
        let owners = Arc::clone(&owners);
        move |event: GlobalHotKeyEvent| {
            let shortcut = owners.lock().unwrap().get(&event.id()).copied();
            let command = match (shortcut, event.state()) {
                (Some(Shortcut::Hold), HotKeyState::Pressed) => Command::HoldPressed,
                (Some(Shortcut::Hold), HotKeyState::Released) => Command::HoldReleased,
                (Some(Shortcut::Toggle), HotKeyState::Pressed) => Command::Toggle,
                (Some(Shortcut::PasteLast), HotKeyState::Pressed) => Command::PasteLast,
                (Some(Shortcut::Workspace), HotKeyState::Pressed) => {
                    _ = requests.send_blocking(Request::OpenWorkspace);
                    return;
                }
                _ => return,
            };
            _ = commands.send(command);
        }
    }));
    cx.set_global(Hotkeys {
        manager: GlobalHotKeyManager::new().ok(),
        registered: Vec::new(),
        owners,
        unavailable: Vec::new(),
    });
    register(config, cx);
}

pub fn register(config: &Config, cx: &mut App) {
    unregister(cx);
    let hotkeys = cx.global_mut::<Hotkeys>();
    for shortcut in Shortcut::ALL {
        let hotkey = shortcut.keys(config).parse::<HotKey>().ok();
        let done = hotkey.filter(|hotkey| {
            hotkeys
                .manager
                .as_ref()
                .is_some_and(|manager| manager.register(*hotkey).is_ok())
        });
        if let Some(hotkey) = done {
            hotkeys.registered.push(hotkey);
            hotkeys.owners.lock().unwrap().insert(hotkey.id(), shortcut);
        } else {
            hotkeys.unavailable.push(shortcut);
        }
    }
}

/// Lets Settings read a new shortcut without the old one firing.
pub fn unregister(cx: &mut App) {
    let hotkeys = cx.global_mut::<Hotkeys>();
    if let Some(manager) = &hotkeys.manager {
        for hotkey in hotkeys.registered.drain(..) {
            _ = manager.unregister(hotkey);
        }
    }
    hotkeys.owners.lock().unwrap().clear();
    hotkeys.unavailable.clear();
}

/// Turns a key press into text such as `Ctrl+Shift+Space`. Returns `None` for
/// a press that would get in the way of normal typing.
pub fn describe(keystroke: &Keystroke) -> Option<String> {
    let held = keystroke.modifiers;
    let key = match keystroke.key.as_str() {
        "" | "control" | "ctrl" | "shift" | "alt" | "platform" | "win" | "function" => return None,
        key if key.len() == 1 => key.to_uppercase(),
        key => key[..1].to_uppercase() + &key[1..],
    };
    let is_function_key = key.len() > 1 && key.starts_with('F') && key[1..].parse::<u8>().is_ok();
    if !(held.control || held.alt || held.platform || is_function_key) {
        return None;
    }
    let mut keys = String::new();
    for (is_held, name) in [
        (held.control, "Ctrl+"),
        (held.shift, "Shift+"),
        (held.alt, "Alt+"),
        (held.platform, "Super+"),
    ] {
        if is_held {
            keys.push_str(name);
        }
    }
    keys.push_str(&key);
    keys.parse::<HotKey>().ok().map(|_| keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcuts_can_be_read_and_are_different() {
        let config = Config::default();
        let ids: std::collections::HashSet<u32> = Shortcut::ALL
            .iter()
            .map(|shortcut| shortcut.keys(&config).parse::<HotKey>().unwrap().id())
            .collect();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn key_presses_become_shortcuts() {
        let press = |keys: &'static str| describe(&Keystroke::parse(keys).unwrap());
        assert_eq!(
            press("ctrl-shift-space").as_deref(),
            Some("Ctrl+Shift+Space")
        );
        assert_eq!(press("ctrl-alt-d").as_deref(), Some("Ctrl+Alt+D"));
        assert_eq!(press("f9").as_deref(), Some("F9"));
        assert_eq!(press("a"), None);
        assert_eq!(press("shift-a"), None);
    }
}

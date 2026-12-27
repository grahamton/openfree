//! Puts text on the clipboard and pastes it into the app in front.

use anyhow::{Context as _, Result};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Ctrl+V was sent. Windows doesn't say whether the app accepted it.
    Pasted,
    /// The text is on the clipboard only.
    Copied,
    /// Another app held the clipboard, so the text is only in the log.
    ClipboardBusy,
}

pub fn copy(text: &str) -> Result<()> {
    // Another program can hold the clipboard for a moment.
    let mut last = None;
    for _ in 0..10 {
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
            Ok(()) => return Ok(()),
            Err(error) => last = Some(error),
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Err(last.unwrap()).context("The clipboard is busy")
}

pub fn paste(text: &str) -> Outcome {
    if copy(text).is_err() {
        return Outcome::ClipboardBusy;
    }
    if !accepts_paste(unsafe { GetForegroundWindow() }) || !wait_for_released_keys() {
        return Outcome::Copied;
    }
    let up = KEYEVENTF_KEYUP;
    let none = KEYBD_EVENT_FLAGS(0);
    let keys = [
        (VK_CONTROL, none),
        (VK_V, none),
        (VK_V, up),
        (VK_CONTROL, up),
    ]
    .map(key);
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    if sent as usize == keys.len() {
        Outcome::Pasted
    } else {
        Outcome::Copied
    }
}

fn key((key, flags): (VIRTUAL_KEY, KEYBD_EVENT_FLAGS)) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

/// The hotkey's own Shift or Alt would turn Ctrl+V into a different command.
fn wait_for_released_keys() -> bool {
    let started = Instant::now();
    while [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0 as i32) } < 0)
    {
        if started.elapsed() > Duration::from_secs(3) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

fn accepts_paste(window: HWND) -> bool {
    if window.is_invalid() {
        return false;
    }
    let mut name = [0; 64];
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;
    let name = String::from_utf16_lossy(&name[..length]);
    // The desktop and the taskbar have nowhere to put text.
    if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&name.as_str()) {
        return false;
    }
    // Windows blocks a normal app from typing into an administrator window.
    is_elevated(unsafe { GetCurrentProcess() }) == Some(true) || !runs_as_admin(window)
}

fn runs_as_admin(window: HWND) -> bool {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) }) else {
        return true;
    };
    // Windows refuses to answer about processes above our own level.
    let elevated = is_elevated(process).unwrap_or(true);
    _ = unsafe { CloseHandle(process) };
    elevated
}

fn is_elevated(process: HANDLE) -> Option<bool> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    let answer = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
    };
    _ = unsafe { CloseHandle(token) };
    answer.ok().map(|()| elevation.TokenIsElevated != 0)
}

//! Windows housekeeping: one running copy, start on login, no stray models.

use crate::Request;
use crate::config::{is_test_run, log};
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DwmSetWindowAttribute};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, INFINITE, SetEvent, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
use windows::core::{BOOL, w};

/// Returns false when OpenFree is already running, after asking that copy to
/// open its workspace.
pub fn claim_single_instance(requests: async_channel::Sender<Request>) -> bool {
    // A test must not wake the copy the user is running.
    let name = if is_test_run() {
        w!("Local\\OpenFreeTestOpenWorkspace")
    } else {
        w!("Local\\OpenFreeOpenWorkspace")
    };
    let Ok(event) = (unsafe { CreateEventW(None, false, false, name) }) else {
        return true;
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        _ = unsafe { SetEvent(event) };
        return false;
    }
    let event = event.0 as usize;
    std::thread::spawn(move || {
        let event = windows::Win32::Foundation::HANDLE(event as *mut _);
        loop {
            unsafe { WaitForSingleObject(event, INFINITE) };
            if requests.send_blocking(Request::OpenWorkspace).is_err() {
                return;
            }
        }
    });
    true
}

/// Puts this process in a job that Windows ends as a whole, so a crash can't
/// leave a model running in the background.
pub fn close_children_on_exit() {
    let result = unsafe {
        CreateJobObjectW(None, None).and_then(|job| {
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            // The handle stays open until this process ends.
            AssignProcessToJobObject(job, GetCurrentProcess())
        })
    };
    if let Err(error) = result {
        log(&format!("job object: {error}"));
    }
}

pub fn handle(window: &gpui_kit::Window) -> Option<HWND> {
    match raw_window_handle::HasWindowHandle::window_handle(window)
        .ok()?
        .as_raw()
    {
        raw_window_handle::RawWindowHandle::Win32(handle) => {
            Some(HWND(handle.hwnd.get() as *mut _))
        }
        _ => None,
    }
}

/// Removes the thin outline Windows 11 draws around every window.
pub fn hide_outline(window: HWND) {
    let none = DWMWA_COLOR_NONE;
    // Windows 10 has no outline and refuses this, which is fine.
    _ = unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_BORDER_COLOR,
            (&raw const none).cast(),
            size_of_val(&none) as u32,
        )
    };
}

/// Holds the interface still when "Animation effects" is off in Windows.
/// Called before a window opens, because the setting can change at any time.
pub fn follow_animation_setting(cx: &mut gpui_kit::App) {
    let mut animates = BOOL(1);
    // Moving is the default, so a failed call changes nothing.
    _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animates).cast()),
            Default::default(),
        )
    };
    cx.set_reduce_motion(!animates.as_bool());
}

pub fn sync_start_on_login(enabled: bool) {
    if is_test_run() {
        return;
    }
    let result = (|| {
        let (run, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
        if enabled {
            let exe = std::env::current_exe()?;
            run.set_value("OpenFree", &format!("\"{}\" --background", exe.display()))
        } else {
            match run.delete_value("OpenFree") {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        }
    })();
    if let Err(error) = result {
        log(&format!("start on login: {error}"));
    }
}

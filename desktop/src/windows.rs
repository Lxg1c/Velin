use crate::{SESSION_ENDED, TARGET_CHANGED};
use std::{mem::size_of, sync::atomic::Ordering};
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, Memory::*, RemoteDesktop::*},
        UI::{
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
use zeroize::Zeroizing;

pub fn work_area(monitor: &tao::monitor::MonitorHandle) -> Option<crate::layout::WorkArea> {
    use tao::platform::windows::MonitorHandleExtWindows;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor.hmonitor() as _, &mut info) } == 0 {
        return None;
    }
    let area = info.rcWork;
    Some(crate::layout::WorkArea {
        origin: (area.left, area.top).into(),
        size: (
            (area.right - area.left) as u32,
            (area.bottom - area.top) as u32,
        )
            .into(),
    })
}

unsafe extern "system" fn on_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if (msg == WM_WTSSESSION_CHANGE
        && matches!(
            wparam as u32,
            WTS_SESSION_LOCK | WTS_REMOTE_DISCONNECT | WTS_CONSOLE_DISCONNECT
        ))
        || (msg == WM_POWERBROADCAST && wparam as u32 == PBT_APMSUSPEND)
    {
        SESSION_ENDED.store(true, Ordering::Release);
    }
    if msg == WM_NCDESTROY {
        unsafe { WTSUnRegisterSessionNotification(hwnd) };
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

pub fn watch_session(window: &Window) {
    let hwnd = window.hwnd() as HWND;
    unsafe {
        SetWindowSubclass(hwnd, Some(on_message), 1, 0);
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }
}

pub fn report(message: &str) {
    let text = message.encode_utf16().chain([0]).collect::<Vec<_>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            w!("Velin"),
            MB_OK | MB_ICONWARNING,
        )
    };
}

pub fn active(window: &Window) -> bool {
    unsafe { GetForegroundWindow() == window.hwnd() as HWND }
}

pub fn open_guide(window: &Window, url: &'static str) -> bool {
    let url = url.encode_utf16().chain([0]).collect::<Vec<_>>();
    // Invoke the registered HTTPS handler directly, without a command line.
    let result = unsafe {
        ShellExecuteW(
            window.hwnd() as HWND,
            w!("open"),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

/// Never derive an insertion target from whichever app happens to be active
/// after the picker is hidden. Remember the original focus, not just its app.
#[derive(PartialEq)]
pub struct Target {
    hwnd: HWND,
    pid: u32,
    tid: u32,
    focus: HWND,
    title: Vec<u16>,
}

impl Target {
    pub fn capture() -> Option<Self> {
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            let tid = GetWindowThreadProcessId(hwnd, &mut pid);
            if hwnd.is_null() || tid == 0 || pid == std::process::id() {
                return None;
            }
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            if GetGUIThreadInfo(tid, &mut info) == 0
                || info.hwndActive != hwnd
                || info.hwndFocus.is_null()
            {
                return None;
            }
            let mut title = vec![0; 2048];
            let len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            title.truncate(len as usize);
            Some(Self {
                hwnd,
                tid,
                pid,
                focus: info.hwndFocus,
                title,
            })
        }
    }

    pub fn insert(&self, value: &str) -> Result<(), &'static str> {
        // A hidden picker can relinquish focus automatically. Do not steal it
        // back from another application, even if the original HWND still exists.
        for _ in 0..15 {
            if unsafe { GetForegroundWindow() } == self.hwnd {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut events = Vec::with_capacity(value.len() * 2);
        for unit in value.encode_utf16() {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                events.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                });
            }
        }
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(|key| unsafe { GetAsyncKeyState(key as i32) < 0 });
        let count = events.len() as u32;
        let result = if held
            || Self::capture().as_ref() != Some(self)
            || SESSION_ENDED.load(Ordering::Acquire)
        {
            Err(TARGET_CHANGED)
        } else if unsafe { SendInput(count, events.as_ptr(), size_of::<INPUT>() as i32) } != count {
            Err("Windows не разрешила ввод. Проверьте права приложения и введённый текст.")
        } else {
            Ok(())
        };
        // INPUT is a Win32 POD structure. Erase the UTF-16 copies before releasing the allocation.
        for event in &mut events {
            unsafe { std::ptr::write_volatile(&mut event.Anonymous.ki.wScan, 0) }
        }
        result
    }
}

struct Clipboard;

impl Clipboard {
    fn open(window: &Window) -> Option<Self> {
        (unsafe { OpenClipboard(window.hwnd() as HWND) } != 0).then(|| Self)
    }

    fn set(&self, format: u32, data: &[u16]) -> bool {
        if format == 0 {
            return false;
        }
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data));
            if handle.is_null() {
                return false;
            }
            let memory = GlobalLock(handle).cast::<u16>();
            if !memory.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), memory, data.len());
                GlobalUnlock(handle);
                if !SetClipboardData(format, handle).is_null() {
                    return true; // Windows owns the handle from this point.
                }
            }
            GlobalFree(handle);
            false
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

pub fn copy(window: &Window, value: &str) -> Option<u64> {
    const CF_UNICODETEXT: u32 = 13;
    let text = Zeroizing::new(value.encode_utf16().chain([0]).collect::<Vec<_>>());
    let board = Clipboard::open(window)?;
    unsafe {
        if EmptyClipboard() == 0 {
            return None;
        }
        // Windows respects these markers. Third-party managers may ignore them.
        for name in [
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
            w!("ExcludeClipboardContentFromMonitorProcessing"),
        ] {
            if !board.set(RegisterClipboardFormatW(name), &[0, 0]) {
                return None;
            }
        }
        if !board.set(CF_UNICODETEXT, &text) {
            return None;
        }
        Some(GetClipboardSequenceNumber() as u64)
    }
}

pub fn clear_if_unchanged(window: &Window, sequence: u64) -> bool {
    let Some(_board) = Clipboard::open(window) else {
        return false;
    };
    unsafe { GetClipboardSequenceNumber() as u64 != sequence || EmptyClipboard() != 0 }
}

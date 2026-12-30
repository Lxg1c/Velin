use crate::{SESSION_ENDED, TARGET_CHANGED};
use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSAlert, NSApplicationActivationOptions, NSPasteboard, NSPasteboardTypeString,
    NSRunningApplication, NSWorkspace, NSWorkspaceSessionDidResignActiveNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSString, NSURL};
use std::{ffi::c_void, ptr::NonNull, sync::atomic::Ordering};
use tao::window::Window;
use zeroize::Zeroizing;

pub fn work_area(monitor: &tao::monitor::MonitorHandle) -> Option<crate::layout::WorkArea> {
    use tao::platform::macos::MonitorHandleExtMacOS;
    // Called on the main event thread. Only borrow this display's NSScreen
    // for the two frame queries, since the display can later disappear.
    let screen = unsafe {
        monitor
            .ns_screen()?
            .cast::<objc2_app_kit::NSScreen>()
            .as_ref()?
    };
    let frame = screen.frame();
    let area = screen.visibleFrame();
    let scale = monitor.scale_factor();
    let origin = monitor.position();
    let left = area.origin.x - frame.origin.x;
    // AppKit measures y from the bottom. Tao uses the top-left corner.
    let top = frame.origin.y + frame.size.height - area.origin.y - area.size.height;
    Some(crate::layout::WorkArea {
        origin: (
            origin.x + (left * scale).round() as i32,
            origin.y + (top * scale).round() as i32,
        )
            .into(),
        size: (
            (area.size.width * scale).floor() as u32,
            (area.size.height * scale).floor() as u32,
        )
            .into(),
    })
}

pub fn report(message: &str) {
    let alert = NSAlert::new(MainThreadMarker::new().unwrap());
    alert.setMessageText(&NSString::from_str("Velin"));
    alert.setInformativeText(&NSString::from_str(message));
    alert.runModal();
}

pub fn watch_session(_: &Window) {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let distributed = NSDistributedNotificationCenter::defaultCenter();
    let lock = RcBlock::new(|_: NonNull<NSNotification>| {
        SESSION_ENDED.store(true, Ordering::Release);
    });
    // Both notification centers keep their registrations for the life of this process.
    unsafe {
        for name in [
            NSWorkspaceWillSleepNotification,
            NSWorkspaceSessionDidResignActiveNotification,
        ] {
            let _ =
                center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &lock);
        }
        let name = NSString::from_str("com.apple.screenIsLocked");
        let _ =
            distributed.addObserverForName_object_queue_usingBlock(Some(&name), None, None, &lock);
    }
}

pub fn copy(_: &Window, value: &str) -> Option<u64> {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let empty = NSString::from_str("");
    for kind in [
        "org.nspasteboard.ConcealedType",
        "org.nspasteboard.TransientType",
    ] {
        if !board.setString_forType(&empty, &NSString::from_str(kind)) {
            return None;
        }
    }
    if !board.setString_forType(&NSString::from_str(value), unsafe {
        NSPasteboardTypeString
    }) {
        return None;
    }
    Some(board.changeCount() as u64)
}

pub fn clear_if_unchanged(_: &Window, sequence: u64) -> bool {
    let board = NSPasteboard::generalPasteboard();
    if board.changeCount() as u64 == sequence {
        board.clearContents();
    }
    true
}

pub fn active(_: &Window) -> bool {
    NSRunningApplication::currentApplication().isActive()
}

pub fn open_guide(_: &Window, url: &'static str) -> bool {
    NSURL::URLWithString(&NSString::from_str(url))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}

type Ref = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementCreateSystemWide() -> Ref;
    fn AXUIElementCopyAttributeValue(element: Ref, attribute: Ref, value: *mut Ref) -> i32;
    fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
    fn AXUIElementGetPid(element: Ref, pid: *mut i32) -> i32;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventKeyboardSetUnicodeString(event: Ref, length: usize, units: *const u16);
    fn CGEventSetFlags(event: Ref, flags: u64);
    fn CGEventPostToPid(pid: i32, event: Ref);
    fn CGEventSourceFlagsState(source: i32) -> u64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFEqual(first: Ref, second: Ref) -> bool;
    fn CFRelease(value: Ref);
}

/// Each instance owns one reference returned by a CF create/copy function.
struct Owned(Ref);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}
impl Owned {
    fn new(raw: Ref) -> Option<Self> {
        (!raw.is_null()).then(|| Self(raw))
    }
    fn attribute(&self, name: &str) -> Option<Self> {
        let key = NSString::from_str(name);
        let mut result = std::ptr::null();
        let status = unsafe {
            AXUIElementCopyAttributeValue(self.0, std::ptr::from_ref(&*key).cast(), &mut result)
        };
        if status == 0 { Self::new(result) } else { None }
    }
}

struct Focus {
    window: Owned,
    element: Owned,
}

impl Focus {
    fn capture(pid: i32) -> Option<Self> {
        let system = Owned::new(unsafe { AXUIElementCreateSystemWide() })?;
        let foreground = system.attribute("AXFocusedApplication")?;
        let mut actual_pid = 0;
        if unsafe { AXUIElementGetPid(foreground.0, &mut actual_pid) } != 0 || actual_pid != pid {
            return None;
        }
        let app = Owned::new(unsafe { AXUIElementCreateApplication(pid) })?;
        unsafe { AXUIElementSetMessagingTimeout(app.0, 0.25) };
        Some(Self {
            window: app.attribute("AXFocusedWindow")?,
            element: app.attribute("AXFocusedUIElement")?,
        })
    }
    fn matches(&self, pid: i32) -> bool {
        Self::capture(pid).is_some_and(|now| unsafe {
            CFEqual(self.window.0, now.window.0) && CFEqual(self.element.0, now.element.0)
        })
    }
}

pub struct Target {
    app: Retained<NSRunningApplication>,
    focus: Option<Focus>,
}

impl Target {
    pub fn capture() -> Option<Self> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let pid = app.processIdentifier();
        if pid <= 0 || pid as u32 == std::process::id() {
            return None;
        }
        let focus = if unsafe { AXIsProcessTrusted() } {
            Focus::capture(pid)
        } else {
            None
        };
        Some(Self { app, focus })
    }

    pub fn insert(&self, value: &str) -> Result<(), &'static str> {
        if !unsafe { AXIsProcessTrusted() } {
            return Err(
                "Разрешите Velin доступ в настройках macOS → Конфиденциальность и безопасность → Универсальный доступ. Вызовите окно заново.",
            );
        }
        let focus = self
            .focus
            .as_ref()
            .ok_or("Не удалось проверить исходное поле. Используйте копирование.")?;
        let pid = self.app.processIdentifier();
        if self.app.isTerminated()
            || !self
                .app
                .activateWithOptions(NSApplicationActivationOptions::empty())
        {
            return Err(TARGET_CHANGED);
        }
        for _ in 0..15 {
            if focus.matches(pid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Per-process delivery prevents a last-instant app switch redirecting the text.
        // Group whole Unicode scalars, never split a UTF-16 surrogate pair.
        let mut units = Zeroizing::new(Vec::with_capacity(20));
        let mut chars = value.chars().peekable();
        while chars.peek().is_some() {
            units.clear();
            while let Some(c) = chars.peek() {
                if units.len() + c.len_utf16() > 20 {
                    break;
                }
                units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
                chars.next();
            }
            if !focus.matches(pid)
                || SESSION_ENDED.load(Ordering::Acquire)
                || unsafe { CGEventSourceFlagsState(0) & 0x1e0000 != 0 }
            {
                return Err(TARGET_CHANGED);
            }
            for down in [true, false] {
                unsafe {
                    let event = Owned::new(CGEventCreateKeyboardEvent(std::ptr::null(), 0, down))
                        .ok_or("Не удалось отправить текст.")?;
                    CGEventSetFlags(event.0, 0);
                    CGEventKeyboardSetUnicodeString(event.0, units.len(), units.as_ptr());
                    CGEventPostToPid(pid, event.0);
                }
            }
        }
        Ok(())
    }
}

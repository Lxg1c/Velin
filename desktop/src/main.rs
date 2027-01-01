#![cfg_attr(windows, windows_subsystem = "windows")]

mod bridge;
#[cfg(target_os = "macos")]
#[path = "macos_unlock.rs"]
mod device_unlock;
#[cfg(windows)]
#[path = "windows_unlock.rs"]
mod device_unlock;
mod hardware;
mod layout;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
mod shortcut;
mod updates;

use bridge::{Reply, Request, Worker, notify, response, send};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use layout::{Layout, Mode};
use serde_json::Value;
use shortcut::Shortcut;
use std::{
    fs,
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};
use wry::WebView;
use zeroize::Zeroizing;

static SESSION_ENDED: AtomicBool = AtomicBool::new(false);
const TARGET_CHANGED: &str = "Фокус изменился. Вернитесь в нужное поле и снова нажмите сочетание.";
const CLIPBOARD_LIFETIME: Duration = Duration::from_secs(30);
type Failure = Box<dyn std::error::Error>;

enum Message {
    Request(Zeroizing<String>),
    Reply(u64, Reply),
    Update(u64, u64, Result<updates::ResultData, String>),
    Expired,
    Shortcut(u32),
    Open,
    Lock,
    Exit,
}

fn tray(proxy: EventLoopProxy<Message>, icon: tray_icon::Icon) -> Result<TrayIcon, Failure> {
    let menu = Menu::new();
    menu.append(&MenuItem::with_id("show", "Открыть Velin", true, None))?;
    menu.append(&MenuItem::with_id("lock", "Заблокировать", true, None))?;
    menu.append(&MenuItem::with_id("exit", "Выйти", true, None))?;
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let _ = proxy.send_event(if event.id == "lock" {
            Message::Lock
        } else if event.id == "exit" {
            Message::Exit
        } else {
            Message::Open
        });
    })));
    Ok(TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Velin")
        .with_icon(icon)
        .build()?)
}

struct App {
    view: WebView,
    window: Window,
    layout: Layout,
    unlocked: bool,
    shortcut: Shortcut,
    worker: Worker,
    target: Option<platform::Target>,
    clipboard: Option<(u64, Instant)>,
    _tray: TrayIcon,
    _instance: fs::File,
}

impl App {
    fn show(&mut self, quick: bool, restoring: bool) {
        // A delayed field response must never target a newly opened picker.
        self.worker.invalidate();
        let target = quick.then(platform::Target::capture).flatten();
        let compact = target.is_some();
        self.window.set_minimized(false);
        if self.unlocked {
            self.layout
                .apply(&self.window, if compact { Mode::Quick } else { Mode::Main });
        } else {
            self.layout.locked(&self.window);
        }
        self.target = target;
        self.window.set_visible(true);
        self.window.set_focus();
        let _ = self.view.focus();
        // A minimized window rejects deviceStatus. Wait for the restore event
        // so the WebView can request the actual login methods exactly once.
        if !restoring {
            self.notify_open();
        }
    }

    fn notify_open(&self) {
        notify(
            &self.view,
            if self.target.is_some() {
                "quick"
            } else {
                "normal"
            },
        );
    }

    fn hide(&mut self) {
        self.layout.save_main(&self.window);
        self.window.set_visible(false);
        self.unlocked = false;
        self.target = None;
        self.worker.lock();
        notify(&self.view, "locked");
    }

    fn answer(&self, id: u64, result: Result<Value, String>) {
        send(&self.view, &response(id, result));
    }

    fn request(&mut self, body: &str) {
        let Ok(value) = serde_json::from_str::<Value>(body) else {
            return;
        };
        let request = Request(value);
        let Some(id) = request.0["id"].as_u64() else {
            return;
        };
        let command = request.0["cmd"].as_str().unwrap_or_default();
        let compact = self.target.is_some();
        if command == "resize" {
            let result = Mode::from_request(&request.0).map(|mode| {
                // Ignore stale resize callbacks racing a lock or a picker transition.
                let expected = match mode {
                    Mode::Auth(_) => !self.unlocked,
                    Mode::Main => self.unlocked && !compact,
                    Mode::Quick => self.unlocked && compact,
                };
                if expected && self.window.is_visible() && !self.window.is_minimized() {
                    self.layout.apply(&self.window, mode);
                }
                Value::Null
            });
            return self.answer(id, result);
        }
        if (!self.window.is_visible() || self.window.is_minimized())
            && !matches!(command, "platform" | "lock")
            && !(command == "state" && !self.unlocked)
        {
            return self.answer(id, Err("Хранилище заблокировано.".into()));
        }
        match command {
            "platform" => self.answer(id, Ok(self.shortcut.platform(compact))),
            "updateStatus" | "checkUpdate" | "setAutoUpdate" | "installUpdate" => {
                if let Err(message) = self.worker.updates.submit(
                    self.worker.generation(),
                    id,
                    &request.0,
                    self.unlocked && !compact,
                    platform::active(&self.window),
                ) {
                    self.answer(id, Err(message));
                }
            }
            "passwordGuide" => self.answer(
                id,
                bridge::password_guide(&request.0, |url| platform::open_guide(&self.window, url)),
            ),
            "hotkey" => {
                let result = self
                    .shortcut
                    .update(request.0["hotkey"].as_str().unwrap_or_default());
                self.answer(id, result.map(|_| self.shortcut.platform(compact)));
            }
            "hide" => {
                self.answer(id, Ok(Value::Null));
                self.hide();
            }
            "insert" if !compact || !platform::active(&self.window) => {
                self.answer(id, Err(TARGET_CHANGED.into()));
            }
            _ => {
                if command == "lock" {
                    self.unlocked = false;
                    self.worker.lock();
                }
                if !self.worker.submit(id, request) {
                    self.answer(id, Err("Перезапустите Velin.".into()));
                }
            }
        }
    }

    fn insert(&mut self, id: u64, value: &str) {
        if !single_line(value) {
            return self.answer(
                id,
                Err("Для многострочного текста используйте копирование.".into()),
            );
        }
        if !platform::active(&self.window) || self.target.is_none() {
            return self.answer(id, Err(TARGET_CHANGED.into()));
        }
        self.window.set_visible(false);
        // Only this explicit selection may send keystrokes, never a delayed
        // response from a previous picker or the main window.
        let result = self.target.as_ref().unwrap().insert(value);
        match result {
            Ok(()) => {
                // Discard the destination, picker and all pending replies. Only
                // the native, idle-limited vault session survives a successful fill.
                self.target = None;
                self.worker.invalidate();
                self.answer(id, Ok(Value::Null));
                notify(&self.view, "filled");
            }
            Err(message) => {
                self.window.set_visible(true);
                self.window.set_focus();
                self.answer(id, Err(message.into()));
            }
        }
    }

    fn clear_clipboard(&mut self, force: bool) {
        if let Some((seq, deadline)) = self.clipboard
            && (force || Instant::now() >= deadline)
            && platform::clear_if_unchanged(&self.window, seq)
        {
            self.clipboard = None;
        }
    }

    fn shutdown(&mut self, flow: &mut ControlFlow) {
        self.layout.save_main(&self.window);
        self.worker.lock();
        self.clear_clipboard(true);
        *flow = ControlFlow::Exit;
    }

    fn update_result(
        &mut self,
        id: u64,
        result: Result<updates::ResultData, String>,
        flow: &mut ControlFlow,
    ) {
        let response = match result {
            Ok(updates::ResultData::Status(status)) => Ok(status),
            Err(error) => Err(error),
            Ok(updates::ResultData::Ready(installer)) => {
                if !self.unlocked
                    || self.target.is_some()
                    || !self.window.is_visible()
                    || self.window.is_minimized()
                    || !platform::active(&self.window)
                    || SESSION_ENDED.load(Ordering::Acquire)
                {
                    return self.answer(id, Err(updates::INACTIVE.into()));
                }
                match installer.launch() {
                    Ok(()) => return self.shutdown(flow),
                    Err(error) => Err(error),
                }
            }
        };
        self.answer(id, response);
    }

    fn receive(&mut self, reply: Reply) {
        match reply {
            Reply::Script(js, unlocked) => {
                if let Some(unlocked) = unlocked {
                    self.unlocked = unlocked;
                    if !unlocked && self.window.is_visible() {
                        self.layout.locked(&self.window);
                    }
                }
                send(&self.view, &js);
            }
            Reply::Field {
                id,
                insert: true,
                value,
            } => self.insert(id, &value),
            Reply::Field { id, value, .. } => {
                if !value.contains('\0')
                    && let Some(sequence) = platform::copy(&self.window, &value)
                {
                    self.clipboard = Some((sequence, Instant::now() + CLIPBOARD_LIFETIME));
                    self.answer(id, Ok(Value::Null));
                } else {
                    self.answer(id, Err("Не удалось скопировать значение.".into()));
                }
            }
        }
    }
}

fn single_line(text: &str) -> bool {
    !text.is_empty()
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

#[test]
fn automatic_input_never_submits_or_tabs() {
    assert!(single_line(" Пример-123! 😊 "));
    for rejected in ["", "a\tb", "a\rb", "a\nb", "a\0b", "a\u{2028}b", "\u{1b}"] {
        assert!(!single_line(rejected));
    }
}

fn run() -> Result<(), Failure> {
    let dir = dirs::data_local_dir()
        .ok_or("data directory unavailable")?
        .join("Velin");
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    }
    let instance = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("desktop.lock"))?;
    if instance.try_lock().is_err() {
        platform::report(
            "Velin уже запущен. Откройте его через значок на панели или сочетание клавиш.",
        );
        return Ok(());
    }
    let mut reader =
        png::Decoder::new(Cursor::new(include_bytes!("../../assets/icon.png"))).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("icon too large")?];
    let info = reader.next_frame(&mut pixels)?;
    let icon = tao::window::Icon::from_rgba(pixels.clone(), info.width, info.height)?;
    let tray_icon = tray_icon::Icon::from_rgba(pixels, info.width, info.height)?;
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Velin")
        .with_inner_size(layout::START)
        .with_min_inner_size(layout::MINIMUM)
        .with_visible(false)
        .with_window_icon(Some(icon))
        .build(&events)?;
    let layout = Layout::new(&window, dir.join("window.json"));
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        device_unlock::set_owner(window.hwnd() as isize);
    }
    platform::watch_session(&window);
    let view = bridge::webview(&window, dir.join("WebView"), events.create_proxy())?;
    let proxy = events.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            let _ = proxy.send_event(Message::Shortcut(event.id()));
        }
    }));
    let mut app = App {
        view,
        window,
        layout,
        unlocked: false,
        shortcut: Shortcut::new(dir.join("hotkey.txt")),
        worker: Worker::spawn(dir, events.create_proxy()),
        target: None,
        clipboard: None,
        _tray: tray(events.create_proxy(), tray_icon)?,
        _instance: instance,
    };
    app.window.set_visible(true);
    app.window.set_focus();
    let _ = app.view.focus();
    let mut minimized = false;
    let mut tick = Instant::now();
    events.run(move |event, _, flow| {
        if SESSION_ENDED.swap(false, Ordering::AcqRel) {
            app.clear_clipboard(true);
            app.hide();
        }
        if Instant::now() >= tick {
            app.layout.save_main(&app.window);
            app.clear_clipboard(false);
            tick = Instant::now() + Duration::from_secs(1);
        }
        let now_minimized = app.window.is_minimized();
        if now_minimized && !minimized {
            app.unlocked = false;
            app.target = None;
            app.worker.lock();
            notify(&app.view, "locked");
        } else if !now_minimized && minimized && !app.unlocked {
            app.layout.locked(&app.window);
            let opening = matches!(&event, Event::UserEvent(Message::Open) | Event::Reopen { .. })
                || matches!(&event, Event::UserEvent(Message::Shortcut(id)) if app.shortcut.matches(*id));
            if app.window.is_visible() && !opening {
                app.notify_open();
            }
        }
        minimized = now_minimized;
        *flow = ControlFlow::WaitUntil(tick);
        match event {
            Event::UserEvent(Message::Request(raw)) => app.request(&raw),
            Event::UserEvent(Message::Reply(generation, reply))
                if generation == app.worker.generation() =>
            {
                app.receive(reply)
            }
            Event::UserEvent(Message::Update(generation, id, result))
                if generation == app.worker.generation() =>
            {
                app.update_result(id, result, flow)
            }
            Event::UserEvent(Message::Expired) => {
                app.worker.invalidate();
                app.unlocked = false;
                app.layout.locked(&app.window);
                notify(&app.view, "locked");
            }
            Event::UserEvent(Message::Shortcut(id)) if app.shortcut.matches(id) => {
                if app.target.is_some() && platform::active(&app.window) {
                    app.hide();
                } else {
                    app.show(true, minimized);
                }
            }
            Event::UserEvent(Message::Open) | Event::Reopen { .. } => app.show(false, minimized),
            Event::UserEvent(Message::Lock) => {
                app.clear_clipboard(true);
                app.hide();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => app.hide(),
            Event::UserEvent(Message::Exit) | Event::LoopDestroyed => {
                app.shutdown(flow);
            }
            _ => {}
        }
    });
}

fn main() {
    if run().is_err() {
        platform::report(
            "Не удалось запустить Velin. Проверьте доступ к папке приложения и системному WebView.",
        );
    }
}

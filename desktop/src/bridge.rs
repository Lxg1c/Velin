use crate::{Message, device_unlock, hardware};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};
use tao::event_loop::EventLoopProxy;
use velin_core::Engine;
use wry::{WebContext, WebView, WebViewBuilder, http::Response};
use zeroize::{Zeroize, Zeroizing};

const MAIN: &str = "velin://localhost/index.html";
#[cfg(windows)]
const ORIGIN: &str = "https://velin.localhost/index.html";
#[cfg(target_os = "macos")]
const ORIGIN: &str = MAIN;

pub fn webview(
    window: &tao::window::Window,
    data: PathBuf,
    proxy: EventLoopProxy<Message>,
) -> wry::Result<WebView> {
    let mut context = WebContext::new(Some(data));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("velin".into(), |_, request| {
            let (kind, body, status) = match request.uri().path() {
                "/index.html" => ("text/html", include_str!("../../ui/index.html"), 200),
                "/style.css" => ("text/css", include_str!("../../ui/style.css"), 200),
                "/app.js" => ("text/javascript", include_str!("../../ui/app.js"), 200),
                _ => ("text/plain", "", 404),
            };
            Response::builder()
                .status(status)
                .header("Content-Type", format!("{kind}; charset=utf-8"))
                .header("Cache-Control", "no-store")
                .header("X-Content-Type-Options", "nosniff")
                .body(body.as_bytes().into())
                .unwrap()
        })
        .with_navigation_handler(|url| url == ORIGIN)
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| wry::PermissionResponse::Deny)
        .with_general_autofill_enabled(false)
        .with_back_forward_navigation_gestures(false)
        .with_incognito(true)
        .with_devtools(false)
        .with_background_color((11, 18, 30, 255))
        .with_ipc_handler(move |request| {
            if request.uri() == ORIGIN && request.body().len() <= 16 * 1024 * 1024 {
                let _ = proxy.send_event(Message::Request(Zeroizing::new(request.into_body())));
            }
        })
        .with_url(MAIN);
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder
            .with_https_scheme(true)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .with_browser_extensions_enabled(false)
    };
    builder.build(window)
}

fn wipe(value: &mut Value) {
    match value {
        Value::String(s) => s.zeroize(),
        Value::Array(values) => values.iter_mut().for_each(wipe),
        Value::Object(object) => object.values_mut().for_each(wipe),
        _ => {}
    }
}

pub struct Request(pub Value);
impl Drop for Request {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

fn script(mut payload: Value) -> Zeroizing<String> {
    // Values are data. Never concatenate unescaped strings into JavaScript.
    let json = Zeroizing::new(payload.to_string());
    wipe(&mut payload);
    let encoded = Zeroizing::new(serde_json::to_string(&*json).unwrap());
    Zeroizing::new(format!("window.receive?.(JSON.parse({}))", *encoded))
}

pub fn notify(view: &WebView, event: &str) {
    send(view, &script(json!({"event":event})));
}

pub fn send(view: &WebView, js: &str) {
    if view.url().is_ok_and(|url| url == ORIGIN) {
        let _ = view.evaluate_script(js);
    }
}

pub fn response(id: u64, result: Result<Value, String>) -> Zeroizing<String> {
    let mut payload = json!({"id":id,"ok":result.is_ok()});
    match result {
        Ok(data) => payload["data"] = data,
        Err(error) => payload["error"] = Value::String(error),
    }
    script(payload)
}

/// Only a native constant can reach the system browser. The WebView itself
/// remains restricted to its bundled page, including during first-run setup.
pub fn password_guide(
    request: &Value,
    open: impl FnOnce(&'static str) -> bool,
) -> Result<Value, String> {
    const OWASP: &str = "https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/en/0x15-V6-Authentication.md#v62-password-security";
    const ITU: &str = "https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.1283-202409-I%21%21PDF-E&lang=e&type=items#page=11";
    // The dispatcher already checked id and cmd. Reject any additional arguments.
    let guide = request
        .as_object()
        .filter(|fields| fields.len() == 3)
        .and_then(|fields| fields.get("guide")?.as_str());
    let url = match guide {
        Some("owasp") => OWASP,
        Some("itu") => ITU,
        _ => return Err("Неизвестный источник рекомендаций.".into()),
    };
    if open(url) {
        Ok(Value::Bool(true))
    } else {
        Err("Не удалось открыть ссылку в браузере.".into())
    }
}

pub enum Reply {
    Script(Zeroizing<String>, Option<bool>),
    Field {
        id: u64,
        insert: bool,
        value: Zeroizing<String>,
    },
}

fn unlock_action(
    engine: &mut Engine,
    dir: &Path,
    req: &Value,
    cmd: &str,
    current: &dyn Fn() -> bool,
) -> Result<Value, String> {
    let bad = "Некорректный запрос быстрого входа.";
    let stale = "Запрос отменён. Попробуйте ещё раз.";
    let fields = match cmd {
        "enableDevice" => 3,
        "enableToken" => 4,
        _ => 2,
    };
    if req.as_object().map(|o| o.len()) != Some(fields) || !current() {
        return Err(bad.into());
    }
    let token = cmd.ends_with("Token");
    match cmd {
        "deviceStatus" => Ok(json!({
            "available":device_unlock::available(),
            "enabled":device_unlock::enabled(dir),
            "persistent":device_unlock::persistent(),
            "tokenAvailable":hardware::available(),
            "tokenEnabled":hardware::enabled(dir),
        })),
        "unlockDevice" | "unlockToken" => {
            let state = engine.request(&json!({"cmd":"state"}))?;
            if state["unlocked"] != false || state["exists"] != true {
                return Err("Нет закрытого хранилища.".into());
            }
            let key = if token {
                hardware::unlock(dir, current)?
            } else {
                device_unlock::unlock(dir)?
            };
            if !current() {
                return Err(stale.into());
            }
            let state = engine.unlock_device(key.as_ref())?;
            if !current() {
                engine.lock();
                return Err(stale.into());
            }
            Ok(state)
        }
        "enableDevice" | "enableToken" => {
            let key = engine.enrollment_key(req["master"].as_str().ok_or(bad)?)?;
            if !current() {
                return Err(stale.into());
            }
            if token {
                let slot = req["slot"]
                    .as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or(bad)?;
                hardware::enable(dir, slot, &key, current)?;
            } else {
                device_unlock::enable(dir, &key)?;
            }
            // A system authentication dialog can outlive a session or screen lock.
            if !current() || engine.expire() {
                if token {
                    hardware::disable(dir)?;
                } else {
                    device_unlock::disable(dir)?;
                }
                return Err("Хранилище заблокировано.".into());
            }
            Ok(Value::Null)
        }
        "disableDevice" | "disableToken" => {
            if engine.request(&json!({"cmd":"state"}))?["unlocked"] != true {
                return Err("Хранилище заблокировано.".into());
            }
            if token {
                hardware::disable(dir)?;
            } else {
                device_unlock::disable(dir)?;
            }
            Ok(Value::Null)
        }
        _ => Err(bad.into()),
    }
}

fn process(
    engine: &mut Engine,
    dir: &Path,
    id: u64,
    req: &Value,
    current: &dyn Fn() -> bool,
) -> Reply {
    let cmd = req["cmd"].as_str().unwrap_or("");
    let result = if matches!(cmd, "copy" | "insert") {
        let Some(index) = req["index"].as_u64().and_then(|i| usize::try_from(i).ok()) else {
            return Reply::Script(response(id, Err("Поле не найдено.".into())), None);
        };
        match engine.checked_field(
            req["entry"].as_str().unwrap_or(""),
            index,
            req["revision"].as_str(),
        ) {
            Ok(value) => {
                return Reply::Field {
                    id,
                    insert: cmd == "insert",
                    value,
                };
            }
            Err(error) => Err(error),
        }
    } else if matches!(
        cmd,
        "deviceStatus"
            | "enableDevice"
            | "disableDevice"
            | "unlockDevice"
            | "enableToken"
            | "disableToken"
            | "unlockToken"
    ) {
        unlock_action(engine, dir, req, cmd, current)
    } else {
        engine.request(req)
    };
    let unlocked = result
        .as_ref()
        .ok()
        .and_then(|state| state["unlocked"].as_bool());
    Reply::Script(response(id, result), unlocked)
}

enum Job {
    Lock,
    Request {
        generation: u64,
        id: u64,
        request: Request,
    },
}

/// One worker owns the vault. Changing generation immediately invalidates pending
/// responses (including long sync operations), before the next lock runs.
pub struct Worker {
    queue: mpsc::Sender<Job>,
    generation: Arc<AtomicU64>,
    pub updates: crate::updates::Updater,
}

impl Worker {
    pub fn spawn(dir: PathBuf, proxy: EventLoopProxy<Message>) -> Self {
        let (queue, rx) = mpsc::channel();
        let current = Arc::new(AtomicU64::default());
        let worker = Self {
            queue,
            generation: current.clone(),
            updates: crate::updates::Updater::spawn(dir.clone(), current.clone(), proxy.clone()),
        };
        std::thread::spawn(move || {
            let mut engine = Engine::new(dir.clone());
            loop {
                let job = rx.recv_timeout(Duration::from_secs(2));
                if engine.expire() {
                    let _ = proxy.send_event(Message::Expired);
                }
                match job {
                    Ok(Job::Lock) => engine.lock(),
                    Ok(Job::Request {
                        generation,
                        id,
                        request,
                    }) => {
                        if current.load(Ordering::Acquire) != generation {
                            continue;
                        }
                        let active = || {
                            current.load(Ordering::Acquire) == generation
                                && !crate::SESSION_ENDED.load(Ordering::Acquire)
                        };
                        let reply = process(&mut engine, &dir, id, &request.0, &active);
                        let _ = proxy.send_event(Message::Reply(generation, reply));
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                }
            }
        });
        worker
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub fn lock(&self) {
        self.invalidate();
        let _ = self.queue.send(Job::Lock);
    }

    pub fn submit(&self, id: u64, request: Request) -> bool {
        self.queue
            .send(Job::Request {
                generation: self.generation(),
                id,
                request,
            })
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_bridge_rejects_injected_material_and_stale_or_locked_enrollment() {
        let dir = tempfile::tempdir().unwrap();
        let mut engine = Engine::new(dir.path().into());
        for cmd in [
            "enableDevice",
            "enableToken",
            "unlockToken",
            "unlockDevice",
            "disableToken",
            "disableDevice",
        ] {
            let mut request = json!({"id":1, "cmd":cmd});
            if cmd.starts_with("enable") {
                request["master"] = json!("fixture");
            }
            if cmd == "enableToken" {
                request["slot"] = json!(2);
            }
            assert!(unlock_action(&mut engine, dir.path(), &request, cmd, &|| false).is_err());
            assert!(unlock_action(&mut engine, dir.path(), &request, cmd, &|| true).is_err());
            request["material"] = json!([0]);
            assert!(unlock_action(&mut engine, dir.path(), &request, cmd, &|| true).is_err());
        }
        assert!(dir.path().read_dir().unwrap().next().is_none());
    }

    #[test]
    fn password_guides_use_only_fixed_browser_destinations() {
        for (guide, expected) in [
            (
                "owasp",
                "https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/en/0x15-V6-Authentication.md#v62-password-security",
            ),
            (
                "itu",
                "https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.1283-202409-I%21%21PDF-E&lang=e&type=items#page=11",
            ),
        ] {
            let req = json!({"id": 1, "cmd": "passwordGuide", "guide": guide});
            let result = password_guide(&req, |url| {
                assert_eq!(url, expected);
                true
            });
            assert_eq!(result, Ok(Value::Bool(true)));
            assert!(password_guide(&req, |_| false).is_err());
        }
    }

    #[test]
    fn password_guides_reject_overrides_before_calling_the_os() {
        for req in [
            json!({"id": 1, "cmd": "passwordGuide"}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": ["owasp"]}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": "ITU"}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": "itu\u{0}other"}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": "https://example.org"}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": "itu", "url": "file:///test"}),
            json!({"id": 1, "cmd": "passwordGuide", "guide": "owasp", "args": []}),
        ] {
            assert!(password_guide(&req, |_| panic!("unexpected browser call")).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Needs Windows desktop session with WebView2"]
    fn bundled_webview_starts_and_roundtrips_ipc() {
        use crate::layout::{Layout, Mode, START};
        use std::time::Instant;
        use tao::{
            event::Event,
            event_loop::{ControlFlow, EventLoopBuilder},
            platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows},
            window::WindowBuilder,
        };
        let mut events = EventLoopBuilder::<Message>::with_user_event()
            .with_any_thread(true)
            .build();
        let window = WindowBuilder::new()
            .with_visible(false)
            .with_inner_size(START)
            .build(&events)
            .unwrap();
        let temp = std::env::temp_dir().join(format!("velin-ipc-test-{}", std::process::id()));
        let mut layout = Layout::new(&window, temp.join("window.json"));
        let width = || {
            window
                .inner_size()
                .to_logical::<u32>(window.scale_factor())
                .width
        };
        // Verify all mode changes with a real hidden platform window. Allow
        // fractional DPI rounding and desktops smaller than the normal view.
        if window.current_monitor().is_some_and(|screen| {
            screen.size().to_logical::<u32>(screen.scale_factor()).width >= 1024
        }) {
            assert!(width().abs_diff(438) <= 1);
            layout.apply(&window, Mode::Main);
            assert!(width().abs_diff(920) <= 1);
            layout.apply(&window, Mode::Quick);
            assert!(width().abs_diff(460) <= 1);
            layout.locked(&window);
            assert!(width().abs_diff(438) <= 1);
        }
        let view = webview(&window, temp, events.create_proxy()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut ready = false;
        events.run_return(|event, _, flow| {
            *flow = ControlFlow::WaitUntil(deadline);
            if let Event::UserEvent(Message::Request(raw)) = event {
                let req = serde_json::from_str::<Value>(&raw).unwrap();
                let value = match req["cmd"].as_str().unwrap() {
                    "platform" => json!({"hotkey":"Ctrl+Shift+Space","os":"windows","quick":false,"hotkeyError":false}),
                    "state" => json!({"unlocked":false,"exists":true,"entries":[],"sync":null}),
                    "deviceStatus" => json!({"available":false,"enabled":false}),
                    "resize" => {
                        layout.apply(&window, Mode::from_request(&req).unwrap());
                        Value::Null
                    }
                    "ready" => { ready = true; *flow = ControlFlow::Exit; return; }
                    _ => return,
                };
                send(&view, &response(req["id"].as_u64().unwrap(), Ok(value)));
                send(&view, "if (document.getElementById('master') && document.styleSheets.length) window.ipc.postMessage(JSON.stringify({cmd:'ready'}));");
            }
            if Instant::now() >= deadline { *flow = ControlFlow::Exit; }
        });
        assert!(
            ready,
            "WebView2 did not render the locked UI at {:?}",
            view.url()
        );
    }

    #[test]
    fn script_roundtrips_untrusted_data() {
        let text = "\")); test() //\n\\♥\u{2028}";
        let js = response(87, Ok(json!({"value":text})));
        let body = js
            .strip_prefix("window.receive?.(JSON.parse(")
            .unwrap()
            .strip_suffix("))")
            .unwrap();
        let inner = serde_json::from_str::<String>(body).unwrap();
        let msg = serde_json::from_str::<Value>(&inner).unwrap();
        assert_eq!(msg, json!({"ok":true,"id":87,"data":{"value":text}}));
    }
}

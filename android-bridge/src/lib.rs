//! Android transport for the shared vault.
use jni::{
    objects::{JByteArray, JClass, JString},
    sys::{jboolean, jbyteArray, jint, jlong, jstring},
    JNIEnv,
};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    ptr,
    sync::Mutex,
    time::{Duration, Instant},
};
use velin_core::{update, Engine};
use zeroize::{Zeroize, Zeroizing};

// The vault executor serializes all ENGINE work, including lock on pause,
// across activity instances. The update executor never holds this mutex.
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn os_action(engine: &mut Engine, req: &Value, id: u64, action: &str) -> Result<Value, String> {
    // The local UI can only request a native flow. QR payloads and device
    // material can never be provided or retrieved through this JSON bridge.
    if id == 0 || req.as_object().map(|o| o.len()) != Some(2) {
        return Err("Некорректный запрос".into());
    }
    if action != "deviceStatus" {
        let state = engine.request(&json!({"cmd":"state"}))?;
        if action == "unlockDevice" {
            if state["exists"] != true || state["unlocked"] != false {
                return Err("Нет закрытого хранилища.".into());
            }
        } else if state["unlocked"] != true {
            return Err("Хранилище заблокировано.".into());
        }
        if action == "approveDesktop" {
            if state["sync"]["mode"] != "lan" {
                return Err("Подключите телефон к компьютеру по Wi-Fi.".into());
            }
            return Ok(json!({"device":action,"id":id,"linked":state["sync"]["url"]}));
        }
    }
    Ok(json!({"device":action,"id":id}))
}

fn dispatch(engine: &mut Engine, req: &Value) -> Result<Value, String> {
    let id = req["id"].as_u64().ok_or("Некорректный запрос")?;
    let data = match req["cmd"].as_str() {
        Some("platform") => json!({
            "os": "android", "quick": false, "hotkey": "", "hotkeyError": false
        }),
        Some(cmd @ ("updateStatus" | "checkUpdate" | "setAutoUpdate" | "installUpdate")) => {
            let bad = "Некорректный запрос обновления.";
            let fields = match cmd {
                "updateStatus" | "checkUpdate" => 2,
                "setAutoUpdate" if req["enabled"].is_boolean() => 3,
                "installUpdate"
                    if req["version"].as_str().is_some_and(|v| {
                        !v.is_empty()
                            && v.len() <= 32
                            && v.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                    }) =>
                {
                    3
                }
                _ => return Err(bad.into()),
            };
            if id == 0 || req.as_object().map(|o| o.len()) != Some(fields) {
                return Err(bad.into());
            }
            if cmd != "updateStatus" && engine.request(&json!({"cmd":"state"}))?["unlocked"] != true
            {
                return Err("Хранилище заблокировано.".into());
            }
            return Ok(json!({"update":req}));
        }
        Some("beginPhone" | "pollPhone" | "cancelPhone" | "enablePhone" | "disablePhone") => {
            return Err("Эта операция доступна только на компьютере.".into());
        }
        Some(
            action @ ("deviceStatus" | "dismissDeviceOffer" | "enableDevice" | "disableDevice"
            | "unlockDevice" | "approveDesktop"),
        ) => {
            return os_action(engine, req, id, action);
        }
        Some("scanQr") => {
            let state = engine.request(&json!({"cmd":"state"}))?;
            if state["exists"] != false || state["unlocked"] != false {
                return Err("Сканирование доступно при первом подключении.".into());
            }
            return Ok(json!({"scanQr": id}));
        }
        Some("copy") => {
            let entry = req["entry"].as_str().ok_or("Выберите запись")?;
            let index = req["index"]
                .as_u64()
                .and_then(|n| n.try_into().ok())
                .ok_or("Выберите поле")?;
            let value = engine.checked_field(entry, index, req["revision"].as_str())?;
            // Only the nested response crosses the WebMessagePort. The field
            // goes directly to Android's clipboard manager on the UI thread.
            return Ok(json!({
                "response": {"id": id, "ok": true, "data": null},
                "clipboard": &*value
            }));
        }
        _ => engine.request(req)?,
    };
    Ok(json!({"response": {"id": id, "ok": true, "data": data}}))
}

fn wipe_strings(value: &mut Value) {
    match value {
        Value::String(s) => s.zeroize(),
        Value::Array(values) => values.iter_mut().for_each(wipe_strings),
        Value::Object(map) => map.values_mut().for_each(wipe_strings),
        _ => {}
    }
}

fn run(mut env: JNIEnv, directory: JString, request: JString) -> Option<jstring> {
    let dir = String::from(env.get_string(&directory).ok()?);
    let raw = Zeroizing::new(String::from(env.get_string(&request).ok()?));
    let mut req: Value = serde_json::from_str(&raw).ok()?;
    let mut guard = ENGINE.lock().ok()?;
    let engine = guard.get_or_insert_with(|| Engine::new(PathBuf::from(dir)));
    let mut result = dispatch(engine, &req).unwrap_or_else(
        |error| json!({"response": {"id": req["id"].as_u64(), "ok": false, "error": error}}),
    );
    wipe_strings(&mut req);
    let wire = Zeroizing::new(result.to_string());
    wipe_strings(&mut result);
    Some(env.new_string(wire.as_str()).ok()?.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeRequest(
    env: JNIEnv,
    _: JClass,
    directory: JString,
    request: JString,
) -> jstring {
    run(env, directory, request).unwrap_or(ptr::null_mut())
}

// Only called with the restricted request produced above. No vault material,
// user-provided paths or endpoints cross the boundary to this worker.
#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeUpdate(
    mut env: JNIEnv,
    _: JClass,
    directory: JString,
    request: JString,
) -> jstring {
    let response = (|| {
        let dir = PathBuf::from(String::from(env.get_string(&directory).ok()?));
        let raw = String::from(env.get_string(&request).ok()?);
        let req: Value = serde_json::from_str(&raw).ok()?;
        let cmd = req["cmd"].as_str()?;
        let result = if cmd == "installUpdate" {
            update::verified_package(&dir, req["version"].as_str()?).map(|apk| json!({"apk":apk}))
        } else {
            update::run(&dir, cmd, req["enabled"].as_bool()).map(|data| json!({"data":data}))
        };
        let body = result.unwrap_or_else(|error| json!({"error":error}));
        Some(env.new_string(body.to_string()).ok()?.into_raw())
    })();
    response.unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeLock(_: JNIEnv, _: JClass) {
    if let Ok(mut guard) = ENGINE.lock() {
        if let Some(mut engine) = guard.take() {
            engine.lock();
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeExpire(
    _: JNIEnv,
    _: JClass,
) -> jboolean {
    ENGINE
        .lock()
        .map(|mut guard| guard.as_mut().is_some_and(Engine::expire))
        .unwrap_or(true) as jboolean
}

// Invoked after an authenticated AndroidKeyStore operation, exclusively by
// MainActivity. Java wipes each byte[] in a finally block after its single use.
#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeDeviceMaterial(
    env: JNIEnv,
    _: JClass,
) -> jbyteArray {
    let value = ENGINE
        .lock()
        .ok()
        .and_then(|mut guard| guard.as_mut()?.device_material().ok());
    value
        .and_then(|m| env.byte_array_from_slice(m.as_ref()).ok())
        .map(|array| array.into_raw())
        .unwrap_or(ptr::null_mut())
}

fn finish_device(
    env: &mut JNIEnv,
    id: jlong,
    material: JByteArray,
    qr: JString,
) -> Result<Value, String> {
    let bad = "Операция недоступна. Войдите с мастер-паролем.";
    if id <= 0 || env.get_array_length(&material).ok() != Some(32) {
        return Err(bad.into());
    }
    let key = Zeroizing::new(env.convert_byte_array(&material).map_err(|_| bad)?);
    // Drop the Java copy before a potentially blocking network exchange.
    env.set_byte_array_region(&material, 0, &[0; 32])
        .map_err(|_| bad)?;
    let mut guard = ENGINE.lock().map_err(|_| bad)?;
    let engine = guard.as_mut().ok_or(bad)?;
    if qr.is_null() {
        engine.unlock_device(&key)
    } else {
        let code = Zeroizing::new(String::from(env.get_string(&qr).map_err(|_| bad)?));
        if !code.starts_with("velin:unlock:1:") || code.len() > 100 {
            return Err("Нужен QR-код разблокировки Velin.".into());
        }
        engine.approve_desktop(&code, &key)?;
        Ok(Value::Null)
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_MainActivity_nativeFinishDevice(
    mut env: JNIEnv,
    _: JClass,
    id: jlong,
    material: JByteArray,
    qr: JString,
) -> jstring {
    let mut response = match finish_device(&mut env, id, material, qr) {
        Ok(data) => json!({"id":id,"ok":true,"data":data}),
        Err(error) => json!({"id":id,"ok":false,"error":error}),
    };
    let wire = Zeroizing::new(response.to_string());
    wipe_strings(&mut response);
    env.new_string(wire.as_str())
        .map(|s| s.into_raw())
        .unwrap_or(ptr::null_mut())
}

// A fill has its own short-lived engine. It cannot inherit a WebView login,
// unlock the main UI, run arbitrary requests, or export more than one field.
struct FillSession {
    owner: jlong,
    started: Instant,
    engine: Engine,
}

static FILL: Mutex<Option<FillSession>> = Mutex::new(None);

fn open_fill(
    slot: &mut Option<FillSession>,
    dir: PathBuf,
    owner: jlong,
    credential: Zeroizing<Vec<u8>>,
    device: bool,
) -> Option<Zeroizing<String>> {
    if owner <= 0 || credential.is_empty() {
        return None;
    }
    let started = Instant::now();
    *slot = None;
    let mut engine = Engine::new(dir);
    let mut state = if device {
        if credential.len() != 32 {
            return None;
        }
        engine.unlock_device(&credential).ok()?
    } else {
        let master = std::str::from_utf8(&credential).ok()?;
        let mut req = json!({"cmd":"unlock", "master": master});
        let result = engine.request(&req);
        wipe_strings(&mut req);
        result.ok()?
    };
    drop(credential);
    let entries = state["entries"].as_array_mut()?;
    for row in entries.iter_mut() {
        row.as_object_mut()?.retain(|key, _| {
            matches!(
                key.as_str(),
                "id" | "revision" | "name" | "account" | "fields"
            )
        });
        for field in row["fields"].as_array_mut()? {
            let label = Value::take(&mut field["label"]);
            wipe_strings(field);
            *field = label;
        }
    }
    let wire = Zeroizing::new(serde_json::to_string(entries).ok()?);
    wipe_strings(&mut state);
    *slot = Some(FillSession {
        owner,
        started,
        engine,
    });
    Some(wire)
}

fn take_field(
    slot: &mut Option<FillSession>,
    owner: jlong,
    entry: &str,
    revision: &str,
    index: jint,
) -> Option<Zeroizing<String>> {
    if slot.as_ref()?.owner != owner {
        return None;
    }
    // Consumed even on a bad revision, an expired request or a stale field.
    let mut fill = slot.take()?;
    if fill.started.elapsed() >= Duration::from_secs(90) {
        return None;
    }
    fill.engine
        .checked_field(entry, index.try_into().ok()?, Some(revision))
        .ok()
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_AutofillActivity_nativeOpen(
    mut env: JNIEnv,
    _: JClass,
    directory: JString,
    owner: jlong,
    bytes: JByteArray,
    device: jboolean,
) -> jstring {
    let mut open = || {
        let dir = PathBuf::from(String::from(env.get_string(&directory).ok()?));
        let credential = Zeroizing::new(env.convert_byte_array(&bytes).ok()?);
        let mut slot = FILL.lock().ok()?;
        let wire = open_fill(&mut slot, dir, owner, credential, device != 0)?;
        env.new_string(wire.as_str()).ok().map(|s| s.into_raw())
    };
    open().unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_AutofillActivity_nativeTake(
    mut env: JNIEnv,
    _: JClass,
    owner: jlong,
    entry: JString,
    revision: JString,
    index: jint,
) -> jstring {
    let mut take = || {
        let entry = String::from(env.get_string(&entry).ok()?);
        let revision = String::from(env.get_string(&revision).ok()?);
        let mut slot = FILL.lock().ok()?;
        let value = take_field(&mut slot, owner, &entry, &revision, index)?;
        env.new_string(value.as_str()).ok().map(|s| s.into_raw())
    };
    take().unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_dev_velin_app_AutofillActivity_nativeClose(
    _: JNIEnv,
    _: JClass,
    owner: jlong,
) {
    if let Ok(mut slot) = FILL.lock() {
        if slot.as_ref().is_some_and(|session| session.owner == owner) {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_bridge_allows_only_status_while_locked_and_never_takes_a_path() {
        let dir = std::env::temp_dir().join(format!("velin-updates-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut engine = Engine::new(dir.clone());
        let status = json!({"id":1, "cmd":"updateStatus"});
        assert_eq!(
            dispatch(&mut engine, &status).unwrap(),
            json!({"update":status})
        );
        let commands = [
            json!({"id":2, "cmd":"installUpdate", "version":"1.0.0"}),
            json!({"id":3, "cmd":"checkUpdate"}),
            json!({"id":4, "cmd":"setAutoUpdate", "enabled":true}),
        ];
        for req in &commands {
            assert!(dispatch(&mut engine, req).is_err());
        }
        engine
            .request(&json!({"cmd":"create", "master":"temporary update test"}))
            .unwrap();
        for req in &commands {
            assert_eq!(dispatch(&mut engine, req).unwrap(), json!({"update":req}));
        }
        for req in [
            json!({"id":0, "cmd":"installUpdate", "version":"1.0.0"}),
            json!({"id":5, "cmd":"installUpdate", "version":"../../file"}),
            json!({"id":6, "cmd":"installUpdate", "version":"1.0.0", "apk":"file.apk"}),
            json!({"id":7, "cmd":"checkUpdate", "url":"https://example.com"}),
            json!({"id":8, "cmd":"setAutoUpdate", "enabled":"true"}),
            json!({"id":9, "cmd":"updateStatus", "extra":false}),
        ] {
            assert!(dispatch(&mut engine, &req).is_err());
        }
        engine.lock();
        assert!(dispatch(&mut engine, &commands[0]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn device_offer_is_readable_while_locked_but_dismissal_requires_an_open_vault() {
        let dir = std::env::temp_dir().join(format!("velin-offer-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut engine = Engine::new(dir.clone());
        let status = json!({"id":1, "cmd":"deviceStatus"});
        let dismiss = json!({"id":2, "cmd":"dismissDeviceOffer"});
        assert_eq!(
            dispatch(&mut engine, &status).unwrap(),
            json!({"id":1, "device":"deviceStatus"})
        );
        assert!(dispatch(&mut engine, &dismiss).is_err());
        for cmd in ["create", "unlock"] {
            engine
                .request(&json!({"cmd":cmd, "master":"temporary offer test password"}))
                .unwrap();
            assert!(dispatch(&mut engine, &status).is_ok());
            assert_eq!(
                dispatch(&mut engine, &dismiss).unwrap(),
                json!({"id":2, "device":"dismissDeviceOffer"})
            );
            assert!(dispatch(
                &mut engine,
                &json!({"id":2, "cmd":"dismissDeviceOffer", "offerDismissed":false})
            )
            .is_err());
            assert!(dispatch(&mut engine, &json!({"id":0, "cmd":"dismissDeviceOffer"})).is_err());
            engine.lock();
            assert!(dispatch(&mut engine, &status).is_ok());
            assert!(dispatch(&mut engine, &dismiss).is_err());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fill_is_isolated_bound_to_one_owner_and_consumed_once() {
        let dir = std::env::temp_dir().join(format!("velin-fill-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut engine = Engine::new(dir.clone());
        let password = "temporary test master 密码";
        engine
            .request(&json!({"cmd":"create", "master": password}))
            .unwrap();
        engine
            .request(
                &json!({"cmd":"save", "entry":null, "name":"Test", "account":"Home",
            "fields":[{"label":"Mail", "secret":false, "value":"private@example.org"},
                      {"label":"Custom", "secret":true, "value":"secret 🔐"}]}),
            )
            .unwrap();
        let key = engine.device_material().unwrap();
        engine.lock();
        let mut slot = None;
        let pass = || Zeroizing::new(password.as_bytes().to_vec());
        let material = || Zeroizing::new(key.to_vec());
        assert!(open_fill(&mut slot, dir.clone(), 1, Zeroizing::new(vec![1; 32]), true).is_none());
        let result = open_fill(&mut slot, dir.clone(), 2, pass(), false).unwrap();
        assert!(!result.contains("private@example.org") && !result.contains("secret"));
        let list: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(list[0]["fields"], json!(["Mail", "Custom"]));
        assert_eq!(list[0]["account"], "Home");
        let id = list[0]["id"].as_str().unwrap();
        let revision = list[0]["revision"].as_str().unwrap();
        assert!(take_field(&mut slot, 1, id, revision, 1).is_none());
        assert_eq!(
            &*take_field(&mut slot, 2, id, revision, 1).unwrap(),
            "secret 🔐"
        );
        assert!(take_field(&mut slot, 2, id, revision, 0).is_none());
        open_fill(&mut slot, dir.clone(), 3, material(), true).unwrap();
        assert!(take_field(&mut slot, 3, id, "stale", 0).is_none());
        assert!(slot.is_none());
        open_fill(&mut slot, dir.clone(), 4, material(), true).unwrap();
        slot.as_mut().unwrap().started -= Duration::from_secs(91);
        assert!(take_field(&mut slot, 4, id, revision, 0).is_none());
        assert!(slot.is_none());
        assert_eq!(
            engine.request(&json!({"cmd":"state"})).unwrap()["unlocked"],
            false
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn copy_does_not_send_field_to_webview() {
        let dir = std::env::temp_dir().join(format!("velin-bridge-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut engine = Engine::new(dir.clone());
        assert!(dispatch(&mut engine, &json!({"id":1,"cmd":"enableDevice"})).is_err());
        assert!(dispatch(&mut engine, &json!({"id":1,"cmd":"approveDesktop"})).is_err());
        assert!(dispatch(&mut engine, &json!({"id":1,"cmd":"unlockDevice"})).is_err());
        engine
            .request(&json!({"cmd":"create", "master":"a test passphrase 123!"}))
            .unwrap();
        assert_eq!(
            dispatch(&mut engine, &json!({"id":2,"cmd":"enableDevice"})).unwrap(),
            json!({"id":2,"device":"enableDevice"})
        );
        assert!(dispatch(&mut engine, &json!({"id":3,"cmd":"approveDesktop"})).is_err());
        assert!(dispatch(&mut engine, &json!({"id":3,"cmd":"enablePhone"})).is_err());
        assert!(dispatch(
            &mut engine,
            &json!({"id":3,"cmd":"approveDesktop","qr":"injected"})
        )
        .is_err());
        assert!(dispatch(
            &mut engine,
            &json!({"id":3,"cmd":"unlockDevice","material":[1]})
        )
        .is_err());
        let state = engine
            .request(&json!({"cmd":"save", "entry":null, "name":"Test",
            "fields":[{"label":"Code", "secret":true, "value":"secret 🔐"}]}))
            .unwrap();
        let entry = &state["entries"][0];
        let req =
            json!({"id":4,"cmd":"copy","entry":entry["id"],"revision":entry["revision"],"index":0});
        let result = dispatch(&mut engine, &req).unwrap();
        assert_eq!(result["response"], json!({"id":4,"ok":true,"data":null}));
        assert_eq!(result["clipboard"], "secret 🔐");
        engine.lock();
        assert!(dispatch(&mut engine, &req).is_err());
        drop(engine);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

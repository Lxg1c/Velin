//! Android transport for the shared vault.
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jstring},
    JNIEnv,
};
use serde_json::{json, Value};
use std::{path::PathBuf, ptr, sync::Mutex};
use velin_core::Engine;
use zeroize::{Zeroize, Zeroizing};

// Activity instances are short-lived. The Java executor serializes all JNI work,
// including lock on pause, across instances in this process.
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn dispatch(engine: &mut Engine, req: &Value) -> Result<Value, String> {
    let id = req["id"].as_u64().ok_or("Некорректный запрос")?;
    let data = match req["cmd"].as_str() {
        Some("platform") => json!({
            "os": "android", "quick": false, "hotkey": "", "hotkeyError": false
        }),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_does_not_send_field_to_webview() {
        let dir = std::env::temp_dir().join(format!("velin-bridge-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut engine = Engine::new(dir.clone());
        engine
            .request(&json!({"cmd":"create", "master":"a test passphrase 123!"}))
            .unwrap();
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

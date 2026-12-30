//! Android transport for the shared vault.
use jni::{
    objects::{JByteArray, JClass, JString},
    sys::{jboolean, jbyteArray, jlong, jstring},
    JNIEnv,
};
use serde_json::{json, Value};
use std::{path::PathBuf, ptr, sync::Mutex};
use velin_core::Engine;
use zeroize::{Zeroize, Zeroizing};

// Activity instances are short-lived. The Java executor serializes all JNI work,
// including lock on pause, across instances in this process.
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
        Some("beginPhone" | "pollPhone" | "cancelPhone" | "enablePhone" | "disablePhone") => {
            return Err("Эта операция доступна только на компьютере.".into());
        }
        Some(
            action @ ("deviceStatus" | "enableDevice" | "disableDevice" | "unlockDevice"
            | "approveDesktop"),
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

#[cfg(test)]
mod tests {
    use super::*;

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

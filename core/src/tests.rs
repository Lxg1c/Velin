use super::*;
use crate::{
    model::Field,
    sync::{Backend, Remote},
};
use std::cell::{Cell, RefCell};
use tempfile::tempdir;

const MASTER: &str = "Тестовая мастер фраза 92!";
const SECRET: &str = "Example data with 🔑";
fn fields(value: &str) -> Vec<Field> {
    vec![Field {
        label: "Код восстановления".into(),
        value: value.into(),
        secret: true,
    }]
}

#[test]
fn roundtrip_and_lifecycle() {
    let dir = tempdir().unwrap();
    let mut engine = Engine::new(dir.path().into());
    let mut other = Engine::new(dir.path().into());
    assert!(engine
        .request(&json!({"cmd":"create","master":"   "}))
        .is_err());
    assert!(!engine.path().exists());
    let start = engine
        .request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    assert_eq!(start["unlocked"], true);
    assert!(other
        .request(&json!({"cmd":"unlock","master":MASTER}))
        .is_err());
    let state = engine
        .request(&json!({"cmd":"save","entry":null,"name":"Steam","fields":fields(SECRET)}))
        .unwrap();
    let item = &state["entries"][0];
    let id = item["id"].as_str().unwrap();
    let revision = item["revision"].as_str().unwrap();
    let disk = storage::read(&engine.path()).unwrap();
    for needle in ["Steam", SECRET, "Код восстановления", MASTER] {
        assert!(!disk.windows(needle.len()).any(|x| x == needle.as_bytes()));
    }
    assert!(!state.to_string().contains(SECRET));
    assert_eq!(engine.field(id, 0).unwrap().as_str(), SECRET);
    assert!(engine.field(id, 1).is_err());
    assert!(engine
        .request(&json!({"cmd":"save","entry":id,"name":"Steam","fields":[]}))
        .is_err());
    assert_eq!(engine.state(), state);
    assert_eq!(storage::read(&engine.path()).unwrap(), disk);
    engine.lock();
    assert!(engine.field(id, 0).is_err());
    assert_eq!(engine.state()["entries"], json!([]));
    assert!(other
        .request(&json!({"cmd":"create","master":MASTER}))
        .is_err());
    assert!(other
        .request(&json!({"cmd":"unlock","master":"Wrong phrase for tests"}))
        .is_err());
    assert_eq!(
        other
            .request(&json!({"cmd":"unlock","master":MASTER}))
            .unwrap(),
        state
    );
    assert_eq!(
        other
            .request(&json!({"cmd":"reveal","entry":id,"index":0}))
            .unwrap(),
        SECRET
    );
    let next=other.request(&json!({"cmd":"save","entry":id,"name":"Steam","fields":fields("changed"),"revision":revision})).unwrap();
    assert!(other.checked_field(id, 0, Some(revision)).is_err());
    assert!(other
        .request(&json!({"cmd":"delete","entry":id,"revision":revision}))
        .is_err());
    assert_eq!(other.state(), next);
    let empty = other
        .request(&json!({"cmd":"delete","entry":id,"revision":next["entries"][0]["revision"]}))
        .unwrap();
    assert_eq!(empty["entries"], json!([]));
    other.session.as_mut().unwrap().active = Instant::now() - IDLE;
    assert!(other.expire());
    assert!(!other.expire());
    assert_eq!(
        other.request(&json!({"cmd":"generate"})).unwrap_err(),
        LOCKED
    );
}

#[test]
fn idle_policy_is_local_authenticated_and_does_not_change_the_vault() {
    let dir = tempdir().unwrap();
    let mut engine = Engine::new(dir.path().into());
    let create = json!({"cmd":"create","master":MASTER});
    let unlock = json!({"cmd":"unlock","master":MASTER});
    let setting = |minutes: u64| json!({"cmd":"setIdle","minutes": minutes});
    assert!(engine.request(&setting(60)).is_err());
    assert_eq!(engine.request(&create).unwrap()["idleMinutes"], 5);
    let bytes = storage::read(&engine.path()).unwrap();
    assert!(engine.enrollment_key("incorrect").is_err());
    assert!(engine.enrollment_key(MASTER).is_ok());
    for rejected in [0, 3, 10, 481, u64::MAX] {
        assert!(engine.request(&setting(rejected)).is_err());
    }
    for accepted in [1, 5, 15, 30, 60, 240, 480] {
        assert_eq!(
            engine.request(&setting(accepted)).unwrap()["idleMinutes"],
            accepted
        );
    }
    assert_eq!(storage::read(&engine.path()).unwrap(), bytes);
    engine.lock();
    assert!(engine.enrollment_key(MASTER).is_err());
    assert_eq!(engine.request(&unlock).unwrap()["idleMinutes"], 480);
    engine.session.as_mut().unwrap().active = Instant::now() - Duration::from_secs(3600);
    assert!(!engine.expire());
    engine.session.as_mut().unwrap().active = Instant::now() - Duration::from_secs(480 * 60);
    assert!(engine.expire());
    let file = dir.path().join("idle.bin");
    let mut data = storage::read(&file).unwrap();
    *data.last_mut().unwrap() ^= 1;
    std::fs::write(&file, data).unwrap();
    assert_eq!(engine.request(&unlock).unwrap()["idleMinutes"], 5);
}

#[test]
fn consecutive_field_reads_refresh_only_the_active_session() {
    let dir = tempdir().unwrap();
    let mut engine = Engine::new(dir.path().into());
    engine
        .request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    let state = engine
        .request(
            &json!({"cmd":"save","entry":null,"name":"Example","fields":[
                {"label":"Email","value":"demo@example.test","secret":false},
                {"label":"Password","value":SECRET,"secret":true}
            ]}),
        )
        .unwrap();
    let entry = &state["entries"][0];
    let id = entry["id"].as_str().unwrap();
    let revision = entry["revision"].as_str();
    let disk = storage::read(&engine.path()).unwrap();

    for (index, expected) in [(0, "demo@example.test"), (1, SECRET)] {
        engine.session.as_mut().unwrap().active = Instant::now() - Duration::from_secs(240);
        let before = Instant::now();
        let field = engine.checked_field(id, index, revision).unwrap();
        assert_eq!(field.as_str(), expected);
        assert!(engine.session.as_ref().unwrap().active >= before);
    }

    engine.session.as_mut().unwrap().active = Instant::now() - IDLE;
    assert_eq!(engine.checked_field(id, 1, revision).unwrap_err(), LOCKED);
    assert!(engine.session.is_none());
    assert_eq!(storage::read(&engine.path()).unwrap(), disk);
}

#[test]
fn rejects_damage_and_domain_mixups() {
    let key = Key::derive(MASTER, crypto::random().unwrap()).unwrap();
    let vault = Vault::default();
    let bytes = key.seal(crypto::VAULT, &vault).unwrap();
    assert_ne!(bytes, key.seal(crypto::VAULT, &vault).unwrap());
    assert!(key.open::<Vault>(LOCAL, &bytes).is_err());
    for idx in [0, 8, 24, 48, bytes.len() - 1] {
        let mut modified = bytes.clone();
        modified[idx] ^= 1;
        assert!(key.open::<Vault>(crypto::VAULT, &modified).is_err());
    }
    for n in [0, 9, 47, 63, bytes.len() - 1] {
        assert!(key.open::<Vault>(crypto::VAULT, &bytes[..n]).is_err());
    }
}

#[test]
fn merge_offline_edits_and_tombstones() {
    let mut base = Vault::default();
    base.save(None, None, "Steam", fields("first")).unwrap();
    let row = &base.list()[0];
    let id = row["id"].as_str().unwrap();
    let mut a = base.clone();
    let mut b = base.clone();
    let mut c = base.clone();
    a.save(Some(id), None, "Steam", fields("A")).unwrap();
    b.save(Some(id), None, "Steam", fields("B")).unwrap();
    c.remove(id, None).unwrap();
    assert!(c.merge(&base).unwrap().list().is_empty());
    assert!(a.merge(&c).unwrap() == a);
    let merged = a.merge(&b).unwrap();
    assert!(merged == b.merge(&a).unwrap());
    assert!(merged == merged.merge(&merged).unwrap());
    assert!(merged.merge(&c).unwrap() == a.merge(&b.merge(&c).unwrap()).unwrap());
    assert_eq!(merged.list().len(), 2);
    assert_eq!(merged.list()[1]["conflict"], true);
    let mut values: Vec<_> = merged
        .list()
        .iter()
        .map(|row| {
            let (_, e) = merged
                .lookup(row["id"].as_str().unwrap(), row["revision"].as_str())
                .unwrap();
            e.fields[0].value.clone()
        })
        .collect();
    values.sort();
    assert_eq!(values, ["A", "B"]);
    let mut resolved = merged.clone();
    let alias = &merged.list()[1];
    resolved
        .remove(alias["id"].as_str().unwrap(), alias["revision"].as_str())
        .unwrap();
    assert_eq!(resolved.merge(&merged).unwrap().list().len(), 1);
}

#[derive(Default)]
struct Cloud {
    data: RefCell<Option<Vec<u8>>>,
    version: Cell<u32>,
    race: Cell<bool>,
}
impl Backend for Cloud {
    fn get(&self) -> Result<Option<Remote>> {
        Ok(self.data.borrow().as_ref().map(|bytes| Remote {
            bytes: bytes.clone(),
            etag: self.version.get().to_string(),
        }))
    }
    fn put(&self, bytes: &[u8], etag: Option<&str>) -> Result<()> {
        if self.race.get() || etag.map(str::to_owned) != self.get()?.map(|r| r.etag) {
            return Err("412".into());
        }
        self.data.replace(Some(bytes.to_vec()));
        self.version.set(self.version.get() + 1);
        Ok(())
    }
}

#[test]
fn two_devices_join_and_reconcile_without_losing_offline_work() {
    let cloud = Cloud::default();
    let key = Key::derive(MASTER, crypto::random().unwrap()).unwrap();
    let mut a = Vault::default();
    a.save(None, None, "Steam", fields(SECRET)).unwrap();
    assert!(sync::reconcile(&cloud, &key, &a, false).is_err());
    sync::reconcile(&cloud, &key, &a, true).unwrap();
    assert!(!cloud
        .data
        .borrow()
        .as_ref()
        .unwrap()
        .windows(SECRET.len())
        .any(|x| x == SECRET.as_bytes()));
    let (key_b, mut b) = sync::download(&cloud, MASTER).unwrap();
    assert!(a == b);
    b.save(None, None, "Mail", fields("B")).unwrap();
    a.save(None, None, "Bank", fields("A")).unwrap();
    sync::reconcile(&cloud, &key_b, &b, false).unwrap();
    cloud.race.set(true);
    assert_eq!(
        sync::reconcile(&cloud, &key, &a, false).err().unwrap(),
        "412"
    );
    assert_eq!(cloud.version.get(), 2);
    cloud.race.set(false);
    let merged = sync::reconcile(&cloud, &key, &a, false).unwrap();
    assert_eq!(merged.list().len(), 3);
    assert!(merged == sync::reconcile(&cloud, &key_b, &b, false).unwrap());
    assert_eq!(cloud.version.get(), 3);
    let wrong_key = Key::derive(MASTER, crypto::random().unwrap()).unwrap();
    assert!(sync::reconcile(&cloud, &wrong_key, &Vault::default(), true).is_err());
    assert_eq!(cloud.version.get(), 3);
}

#[test]
fn password_length_and_uniqueness() {
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..128 {
        let p = crypto::password().unwrap();
        assert_eq!(p.len(), 24);
        assert!(seen.insert(p));
    }
}

#[test]
fn custom_icon_is_optional_validated_and_scoped_to_one_entry() {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let dir = tempdir().unwrap();
    let mut engine = crate::Engine::new(dir.path().into());
    engine
        .request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    let mut request = json!({"cmd":"save","entry":null,"name":"Steam","fields":fields(SECRET)});
    let original = engine.request(&request).unwrap();
    assert_eq!(original["entries"][0]["avatar"], "");
    let old_data = serde_json::to_string(&engine.session.as_ref().unwrap().local).unwrap();
    assert!(!old_data.contains("avatar"));
    let old: Local = serde_json::from_str(&old_data).unwrap();
    let old_bytes = storage::read(&engine.path()).unwrap();
    for bad in [
        json!("https://example.com/favicon.ico"),
        json!(42),
        json!("<svg>"),
        json!("A".repeat(12287)),
        json!("!".repeat(12288)),
        json!("A".repeat(12289)),
    ] {
        request["avatar"] = bad;
        assert!(engine.request(&request).is_err());
        assert!(storage::read(&engine.path()).unwrap() == old_bytes);
    }
    let icon = STANDARD.encode([123u8; 48 * 48 * 4]);
    request["avatar"] = json!(icon);
    request["account"] = json!("Second");
    let state = engine.request(&request).unwrap();
    let entry = state["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["account"] == "Second")
        .unwrap();
    assert!(entry["avatar"] == icon);
    let merged = old
        .vault
        .merge(&engine.session.as_ref().unwrap().local.vault)
        .unwrap();
    assert_eq!(
        merged.list().iter().filter(|e| e["avatar"] == icon).count(),
        1
    );
    assert!(!storage::read(&engine.path())
        .unwrap()
        .windows(64)
        .any(|s| s == &icon.as_bytes()[..64]));
    engine.lock();
    engine
        .request(&json!({"cmd":"unlock","master":MASTER}))
        .unwrap();
    let edit = json!({"cmd":"edit","entry":entry["id"]});
    assert!(engine.request(&edit).unwrap()["avatar"] == icon);
    request["entry"] = entry["id"].clone();
    request["revision"] = entry["revision"].clone();
    request.as_object_mut().unwrap().remove("avatar");
    engine.request(&request).unwrap();
    let latest = engine.request(&edit).unwrap();
    assert!(latest["avatar"] == icon);
    request["revision"] = latest["revision"].clone();
    request["avatar"] = Value::Null;
    engine.request(&request).unwrap();
    assert_eq!(engine.request(&edit).unwrap()["avatar"], "");
}

#[test]
fn master_is_manual_and_strength_is_advisory() {
    let dir = tempdir().unwrap();
    let mut engine = Engine::new(dir.path().into());
    assert!(engine.request(&json!({"cmd":"generateMaster"})).is_err());
    for blank in ["", "  "] {
        assert!(engine
            .request(&json!({"cmd":"create","master":blank}))
            .is_err());
    }
    assert!(!engine.path().exists());
    engine
        .request(&json!({"cmd":"create","master":"Я"}))
        .unwrap();
    let password = engine.request(&json!({"cmd":"generate"})).unwrap();
    assert_eq!(password.as_str().unwrap().len(), 24);
    engine.lock();
    assert!(engine
        .request(&json!({"cmd":"unlock","master":"я"}))
        .is_err());
    engine
        .request(&json!({"cmd":"unlock","master":"Я"}))
        .unwrap();
}

#[test]
fn device_key_is_scoped_to_native_code_and_one_vault() {
    let dir = tempdir().unwrap();
    let mut engine = Engine::new(dir.path().into());
    assert!(engine.device_material().is_err());
    engine
        .request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    let material = engine.device_material().unwrap();
    for cmd in ["deviceMaterial", "approveDesktop", "unlockDevice"] {
        assert!(engine.request(&json!({"cmd":cmd})).is_err());
    }
    assert!(engine.unlock_device(material.as_ref()).is_err());
    assert!(engine
        .request(&json!({"cmd":"enablePhone","device":"unknown"}))
        .is_err());
    engine.lock();
    assert!(engine.device_material().is_err());
    assert!(engine.unlock_device(&[1; 32]).is_err());
    assert!(engine.unlock_device(&[1; 31]).is_err());
    assert!(engine.session.is_none());
    assert_eq!(
        engine.unlock_device(material.as_ref()).unwrap()["unlocked"],
        true
    );
    let second = tempdir().unwrap();
    let mut other = Engine::new(second.path().into());
    other
        .request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    other.lock();
    assert!(other.unlock_device(material.as_ref()).is_err());
}

#[test]
fn lan_real_socket_enrollment_sync_restart_and_revocation() {
    fn run(host: &mut Engine, client: &mut Engine, request: Value) -> Result<Value> {
        std::thread::scope(|scope| {
            let client = scope.spawn(move || client.request(&request));
            while !client.is_finished() {
                host.expire();
                std::thread::sleep(Duration::from_millis(15));
            }
            client.join().unwrap()
        })
    }
    let a = tempdir().unwrap();
    let b = tempdir().unwrap();
    let c = tempdir().unwrap();
    let mut host = Engine::new(a.path().into());
    let mut client = Engine::new(b.path().into());
    let mut uninvited = Engine::new(c.path().into());
    host.request(&json!({"cmd":"create","master":MASTER}))
        .unwrap();
    host.request(&json!({"cmd":"hostLan"})).unwrap();
    let issue = json!({"cmd":"pairCode"});
    let cancelled = host.request(&issue).unwrap();
    host.request(&json!({"cmd":"cancelPair"})).unwrap();
    let make_request = |code: &Value| json!({"cmd":"joinLan","master":MASTER,"address":"127.0.0.1","code":code["code"]});
    assert!(run(&mut host, &mut client, make_request(&cancelled)).is_err());
    let invite = host.request(&issue).unwrap();
    assert!(invite["qr"].as_array().unwrap().len() > 21);
    let joined = run(&mut host, &mut client, make_request(&invite)).unwrap();
    assert!(run(&mut host, &mut uninvited, make_request(&invite)).is_err());
    let id = &joined["sync"]["device"];
    assert_eq!(host.state()["sync"]["devices"][0], *id);
    assert_eq!(host.state()["sync"]["pairing"], false);
    let data = json!({"cmd":"save","entry":null,"name":"Steam","account":"Игры","avatar":"A".repeat(12288),"fields":fields(SECRET)});
    client.request(&data).unwrap();
    let many:Vec<_>=(0..1000).map(|i|json!({"label":format!("Код {i}"),"value":format!("запасной код {i}"),"secret":true})).collect();
    host.request(
        &json!({"cmd":"save","entry":null,"name":"Steam","account":"Второй","fields":many}),
    )
    .unwrap();
    let sync = json!({"cmd":"sync"});
    let merged = run(&mut host, &mut client, sync.clone()).unwrap();
    assert_eq!(merged["entries"].as_array().unwrap().len(), 2);
    assert_eq!(merged["entries"], host.state()["entries"]);
    let second = merged["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["account"] == "Второй")
        .unwrap();
    assert_eq!(second["fields"].as_array().unwrap().len(), 1000);
    assert_eq!(
        &**client.field(second["id"].as_str().unwrap(), 999).unwrap(),
        "запасной код 999"
    );
    host.lock();
    assert!(client.request(&sync).is_err());
    client.lock();
    for device in [&mut host, &mut client] {
        device
            .request(&json!({"cmd":"unlock","master":MASTER}))
            .unwrap();
    }
    run(&mut host, &mut client, sync.clone()).unwrap();
    let enable = json!({"cmd":"enablePhone","device":id});
    let begin = json!({"cmd":"beginPhone"});
    let poll = json!({"cmd":"pollPhone"});
    let material = client.device_material().unwrap();
    assert_eq!(host.request(&enable).unwrap()["phoneId"], *id);
    let file = a.path().join("approval.bin");
    let settings = storage::read(&file).unwrap();
    let raw = serde_json::to_string(&*material).unwrap();
    assert!(!String::from_utf8_lossy(&settings).contains(&raw));
    assert!(!settings.windows(32).any(|s| s == material.as_slice()));
    assert!(host.request(&begin).is_err());
    assert_eq!(
        host.request(&json!({"cmd":"disablePhone"})).unwrap()["phone"],
        false
    );
    assert!(!file.exists());
    host.lock();
    assert!(host.request(&begin).is_err());
    host.request(&json!({"cmd":"unlock","master":MASTER}))
        .unwrap();
    host.request(&enable).unwrap();
    host.lock();
    assert!(host
        .request(&json!({"cmd":"beginPhone","address":"192.168.9.9"}))
        .is_err());
    assert_eq!(host.state()["phone"], true);
    let initial = host.request(&begin).unwrap();
    assert_eq!(initial["remaining"], 90);
    assert_eq!(initial["address"], "127.0.0.1");
    assert!(initial["qr"].as_array().unwrap().len() > 21);
    assert!(host.request(&poll).unwrap().is_null());
    let cancelled = host.waiting.as_ref().unwrap().payload.clone();
    host.request(&json!({"cmd":"cancelPhone"})).unwrap();
    assert!(host.request(&poll).is_err());
    host.request(&begin).unwrap();
    host.waiting.as_mut().unwrap().timeout();
    assert!(host.request(&poll).is_err());
    assert!(host.waiting.is_none());
    host.request(&begin).unwrap();
    let payload = host.waiting.as_ref().unwrap().payload.clone();
    assert_ne!(payload, cancelled);
    assert!(client
        .approve_desktop(&cancelled, material.as_ref())
        .is_err());
    assert!(client
        .approve_desktop(
            &payload.replace("127.0.0.1", "127.0.0.2"),
            material.as_ref()
        )
        .is_err());
    assert!(client.approve_desktop(&payload, &[1; 32]).is_err());
    assert!(client
        .approve_desktop("velin:1:127.0.0.1:BAD", material.as_ref())
        .is_err());
    assert!(host.session.is_none());
    std::thread::scope(|scope| {
        let task = scope.spawn(|| client.approve_desktop(&payload, material.as_ref()));
        while !task.is_finished() && host.session.is_none() {
            host.request(&poll).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }
        task.join().unwrap().unwrap();
    });
    assert_eq!(host.state()["unlocked"], true);
    assert_eq!(host.state()["entries"], merged["entries"]);
    assert!(host.request(&poll).is_err());
    assert!(client.approve_desktop(&payload, material.as_ref()).is_err());
    run(&mut host, &mut client, sync.clone()).unwrap();
    host.request(&json!({"cmd":"revoke","device":id})).unwrap();
    assert_eq!(host.state()["phone"], false);
    assert!(!file.exists());
    assert!(run(&mut host, &mut client, sync).is_err());
    host.lock();
    assert!(host.request(&begin).is_err());
    assert_eq!(client.state()["entries"], merged["entries"]);
}

#[test]
fn csv_selection_is_temporary_atomic_and_redacted() {
    let dir = tempdir().unwrap();
    let mut e = Engine::new(dir.path().into());
    e.request(&json!({"cmd":"create","master":MASTER})).unwrap();
    let request = json!({"cmd":"previewCsv","csv":"name,url,username,password\nA,https://a.org,demo,unselected\nB,https://b.org,demo,selected-pass\n"});
    let preview = e.request(&request).unwrap();
    assert!(!preview.to_string().contains("selected-pass"));
    let import = json!({"cmd":"importCsv","indices":[1]});
    let state = e.request(&import).unwrap();
    assert_eq!(state["entries"].as_array().unwrap().len(), 1);
    assert_eq!(state["entries"][0]["name"], "B");
    assert!(e.request(&import).is_err());
    assert_eq!(e.request(&request).unwrap()["rows"][1]["duplicate"], true);
    e.request(&json!({"cmd":"cancelCsv"})).unwrap();
    assert!(e.request(&import).is_err());
}

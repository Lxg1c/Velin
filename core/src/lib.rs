//! Native password vault shared by the desktop and Android shells.
mod crypto;
mod import;
mod lan;
mod model;
mod storage;
mod sync;
pub mod update;

use crate::{
    crypto::{Key, LOCAL},
    lan::approval,
    model::Vault,
    sync::{Connection, WebDav},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::File,
    path::PathBuf,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

type Result<T> = std::result::Result<T, String>;
const LOCKED: &str = "Хранилище заблокировано.";
const BAD: &str = "Некорректный запрос.";
const IDLE: Duration = Duration::from_secs(300);
const IDLE_TAG: &[u8; 8] = b"VIDLE001";

fn idle_period(minutes: u64) -> Result<Duration> {
    match minutes {
        1 | 5 | 15 | 30 | 60 | 240 | 480 => Ok(Duration::from_secs(minutes * 60)),
        _ => Err("Выберите время автоблокировки из списка.".into()),
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Local {
    vault: Vault,
    connection: Option<Connection>,
    #[serde(default)]
    lan: Option<lan::Link>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    phone: Option<String>,
}

struct Session {
    _guard: File,
    key: Key,
    local: Local,
    active: Instant,
    idle: Duration,
    host: Option<lan::Host>,
    pending: Option<import::Import>,
}

pub struct Engine {
    dir: PathBuf,
    session: Option<Session>,
    waiting: Option<approval::Waiting>,
}

fn param<'a>(req: &'a Value, key: &str) -> Result<&'a str> {
    req.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BAD.into())
}

fn config(req: &Value) -> Result<Connection> {
    Connection::new(
        param(req, "url")?,
        param(req, "login")?,
        param(req, "password")?,
    )
}

impl Engine {
    /// Pass a dedicated directory in the private, non-roaming app data area.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            session: None,
            waiting: None,
        }
    }

    pub fn lock(&mut self) {
        self.waiting = None;
        self.session = None;
    }

    pub fn expire(&mut self) -> bool {
        if self
            .waiting
            .as_ref()
            .is_some_and(approval::Waiting::expired)
        {
            self.waiting = None;
        }
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.active.elapsed() >= s.idle)
        {
            self.lock();
            true
        } else {
            if self.session.as_ref().is_some_and(|s| s.host.is_some()) {
                self.serve();
            }
            false
        }
    }

    fn serve(&mut self) {
        let path = self.path();
        let Some(s) = self.session.as_mut() else {
            return;
        };
        let Some(host) = s.host.as_mut() else {
            return;
        };
        for _ in 0..4 {
            let Some(packet) = host.next() else {
                break;
            };
            let mut next = s.local.clone();
            let Some(lan::Link::Host { devices, .. }) = &mut next.lan else {
                break;
            };
            let Ok((reply, changed)) = host.accept(&packet, &s.key, &mut next.vault, devices)
            else {
                continue;
            };
            if changed {
                let Ok(bytes) = s.key.seal(LOCAL, &next) else {
                    continue;
                };
                if storage::write(&path, &bytes, false).is_err() {
                    continue;
                }
                if packet.registration {
                    if let Some(lan::Link::Host { devices, .. }) = &next.lan {
                        for (id, key) in devices {
                            host.allow(id, key.clone());
                        }
                    }
                }
                s.local = next;
            }
            let _ = packet.reply.try_send(reply);
        }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("velin.bin")
    }

    fn state(&self) -> Value {
        if let Some(s) = &self.session {
            let sync = s
                .local
                .lan
                .as_ref()
                .map(|link| link.status(s.host.as_ref()))
                .or_else(|| {
                    s.local
                        .connection
                        .as_ref()
                        .map(|c| json!({"mode":"webdav","url":c.url,"login":c.login}))
                });
            let phone = s
                .local
                .phone
                .as_ref()
                .filter(|_| approval::available(&self.dir));
            json!({"exists":true,"unlocked":true,"entries":s.local.vault.list(),"sync":sync,
                "phoneId":phone, "phone":phone.is_some(), "idleMinutes":s.idle.as_secs()/60})
        } else {
            let exists = self.path().try_exists().unwrap_or(true);
            json!({"exists":exists,"unlocked":false,"entries":[],"sync":null,
                "phone":exists && approval::available(&self.dir)})
        }
    }

    fn start(&mut self, cmd: &str, req: &Value) -> Result<()> {
        if self.session.is_some() {
            return Err("Сначала заблокируйте хранилище.".into());
        }
        self.waiting = None;
        let guard = storage::acquire(&self.dir)?;
        let path = self.path();
        let master = param(req, "master")?;
        let (key, local) = if cmd == "unlock" {
            let bytes = storage::read(&path)?;
            let key = Key::from_file(master, &bytes)?;
            let local: Local = key.open(LOCAL, &bytes)?;
            local.vault.validate()?;
            (key, local)
        } else {
            if path.try_exists().unwrap_or(true) {
                return Err("Хранилище уже существует.".into());
            }
            let (key, local) = if cmd == "join" {
                let connection = config(req)?;
                let (key, vault) = sync::download(&WebDav::new(&connection)?, master)?;
                (
                    key,
                    Local {
                        vault,
                        connection: Some(connection),
                        lan: None,
                        phone: None,
                    },
                )
            } else if cmd == "joinLan" {
                let (link, key, vault) = lan::pair(
                    param(req, "address")?,
                    param(req, "code")?,
                    Some(master),
                    None,
                )?;
                (
                    key.ok_or(BAD)?,
                    Local {
                        vault,
                        connection: None,
                        lan: Some(link),
                        phone: None,
                    },
                )
            } else {
                (
                    Key::derive(master, crypto::random()?)?,
                    Local {
                        vault: Vault::default(),
                        connection: None,
                        lan: None,
                        phone: None,
                    },
                )
            };
            storage::write(&path, &key.seal(LOCAL, &local)?, true)?;
            (key, local)
        };
        self.install(guard, key, local);
        Ok(())
    }

    fn install(&mut self, guard: File, key: Key, local: Local) {
        self.waiting = None;
        // Keep this preference local, authenticated and independent of vault sync.
        // A missing file, old vault or damaged setting restores the short timeout.
        let idle = storage::read(&self.dir.join("idle.bin"))
            .and_then(|bytes| key.open::<u64>(IDLE_TAG, &bytes))
            .and_then(idle_period)
            .unwrap_or(IDLE);
        let host = match &local.lan {
            Some(lan::Link::Host { devices, .. }) => lan::Host::start(devices).ok(),
            _ => None,
        };
        self.session = Some(Session {
            _guard: guard,
            key,
            local,
            active: Instant::now(),
            idle,
            host,
            pending: None,
        });
    }

    /// Native only. Never return this value via a WebView request or log it.
    pub fn device_material(&mut self) -> Result<Zeroizing<[u8; 32]>> {
        self.expire();
        Ok(self.session.as_ref().ok_or(LOCKED)?.key.material().clone())
    }

    /// Proof of the original password is required before enrolling a new
    /// desktop unlock method. An unattended session is not sufficient.
    pub fn enrollment_key(&mut self, master: &str) -> Result<Zeroizing<[u8; 32]>> {
        self.expire();
        let session = self.session.as_ref().ok_or(LOCKED)?;
        let supplied = Key::derive(master, *session.key.salt())?;
        if !bool::from(supplied.material().ct_eq(session.key.material().as_ref())) {
            return Err("Неверный мастер-пароль.".into());
        }
        self.device_material()
    }

    /// Called only by the OS bridge after it unwraps a key for this installation.
    pub fn unlock_device(&mut self, material: &[u8]) -> Result<Value> {
        if self.session.is_some() {
            return Err(BAD.into());
        }
        let guard = storage::acquire(&self.dir)?;
        let bytes = storage::read(&self.path())?;
        let key = Key::from_device(material, &bytes)?;
        let local: Local = key.open(LOCAL, &bytes).map_err(|_| approval::INVALID)?;
        local.vault.validate()?;
        self.install(guard, key, local);
        Ok(self.state())
    }

    pub fn approve_desktop(&mut self, qr: &str, material: &[u8]) -> Result<()> {
        self.expire();
        let s = self.session.as_ref().ok_or(LOCKED)?;
        if !bool::from(material.ct_eq(s.key.material().as_ref())) {
            return Err(approval::INVALID.into());
        }
        approval::approve(s.local.lan.as_ref(), qr, &s.key)
    }

    fn poll_phone(&mut self) -> Result<Value> {
        let waiting = self.waiting.as_mut().ok_or(approval::EXPIRED)?;
        let Some(packet) = waiting.next() else {
            return Ok(Value::Null);
        };
        let waiting = self.waiting.take().ok_or(approval::EXPIRED)?;
        let guard = storage::acquire(&self.dir)?;
        let bytes = storage::read(&self.path())?;
        let key = waiting.open(&packet, &bytes)?;
        let local: Local = key.open(LOCAL, &bytes)?;
        local.vault.validate()?;
        waiting.verify(&local)?;
        // Release the one-shot listener before restarting normal LAN sync.
        drop(waiting);
        self.install(guard, key, local);
        let _ = packet.reply.try_send(b"accepted".to_vec());
        Ok(self.state())
    }

    pub fn checked_field(
        &mut self,
        entry: &str,
        index: usize,
        revision: Option<&str>,
    ) -> Result<Zeroizing<String>> {
        self.expire();
        let s = self.session.as_mut().ok_or(LOCKED)?;
        let field = s
            .local
            .vault
            .lookup(entry, revision)?
            .1
            .fields
            .get(index)
            .ok_or(BAD)?;
        s.active = Instant::now();
        Ok(Zeroizing::new(field.value.clone()))
    }

    pub fn field(&mut self, entry: &str, index: usize) -> Result<Zeroizing<String>> {
        self.checked_field(entry, index, None)
    }

    /// The caller wraps data/errors for its native bridge, and must never log payloads.
    pub fn request(&mut self, req: &Value) -> Result<Value> {
        self.expire();
        let cmd = param(req, "cmd")?;
        match cmd {
            "state" => return Ok(self.state()),
            "beginPhone" if self.session.is_none() && self.path().is_file() => {
                self.waiting = None;
                let (waiting, info) = approval::Waiting::begin(&self.dir, req["address"].as_str())?;
                self.waiting = Some(waiting);
                return Ok(info);
            }
            "pollPhone" => return self.poll_phone(),
            "cancelPhone" => {
                self.waiting = None;
                return Ok(Value::Null);
            }
            "lock" => {
                self.lock();
                return Ok(self.state());
            }
            "create" | "join" | "joinLan" | "unlock" => {
                self.start(cmd, req)?;
                return Ok(self.state());
            }
            "reveal" => {
                let index = req["index"]
                    .as_u64()
                    .and_then(|i| usize::try_from(i).ok())
                    .ok_or(BAD)?;
                let value =
                    self.checked_field(param(req, "entry")?, index, req["revision"].as_str())?;
                return Ok(Value::String(value.to_string()));
            }
            _ => {}
        }
        let path = self.path();
        let s = self.session.as_mut().ok_or(LOCKED)?;
        let revision = req["revision"].as_str();
        match cmd {
            "setIdle" => {
                let minutes = req["minutes"].as_u64().ok_or(BAD)?;
                let idle = idle_period(minutes)?;
                storage::write(
                    &self.dir.join("idle.bin"),
                    &s.key.seal(IDLE_TAG, &minutes)?,
                    false,
                )?;
                s.idle = idle;
                s.active = Instant::now();
                return Ok(json!({"idleMinutes":minutes}));
            }
            "touch" | "generate" | "edit" => {
                s.active = Instant::now();
                return match cmd {
                    "touch" => Ok(Value::Null),
                    "generate" => Ok(Value::String(crypto::password()?)),
                    _ => s.local.vault.edit(param(req, "entry")?, revision),
                };
            }
            "previewCsv" => {
                s.pending = None;
                let (batch, preview) = import::parse(param(req, "csv")?, &s.local.vault)?;
                s.pending = Some(batch);
                s.active = Instant::now();
                return Ok(preview);
            }
            "cancelCsv" => {
                s.pending = None;
                return Ok(Value::Null);
            }
            "pairCode" => {
                s.active = Instant::now();
                return s
                    .host
                    .as_mut()
                    .ok_or("Проверьте Wi-Fi и повторите синхронизацию.")?
                    .invite(req["address"].as_str());
            }
            "cancelPair" => {
                if let Some(h) = s.host.as_mut() {
                    h.cancel();
                }
                return Ok(Value::Null);
            }
            "save" | "delete" | "sync" | "connect" | "disconnect" | "hostLan" | "connectLan"
            | "revoke" | "importCsv" | "enablePhone" | "disablePhone" => {}
            _ => return Err(BAD.into()),
        }
        // Only commit to memory after durable storage succeeds.
        let mut next = s.local.clone();
        let mut start_host = None;
        if matches!(cmd, "connect" | "connectLan" | "hostLan")
            && (next.lan.is_some() || next.connection.is_some())
        {
            return Err("Сначала отключите текущую синхронизацию.".into());
        }
        match cmd {
            "enablePhone" => {
                let id = param(req, "device")?;
                approval::enable(&self.dir, next.lan.as_ref(), id, &s.key)?;
                next.phone = Some(id.to_owned());
            }
            "disablePhone" => {
                approval::disable(&self.dir)?;
                next.phone = None;
            }
            "save" => {
                let id = match req.get("entry") {
                    Some(Value::Null) => None,
                    Some(Value::String(id)) => Some(id.as_str()),
                    _ => return Err(BAD.into()),
                };
                let avatar = match req.get("avatar") {
                    None => None,
                    Some(Value::Null) => Some(""),
                    Some(Value::String(raw)) => Some(raw.as_str()),
                    _ => return Err(BAD.into()),
                };
                let fields = serde_json::from_value(req["fields"].clone()).map_err(|_| BAD)?;
                next.vault.save_account(
                    id,
                    revision,
                    param(req, "name")?,
                    req["account"].as_str().unwrap_or_default(),
                    avatar,
                    fields,
                )?;
            }
            "delete" => next.vault.remove(param(req, "entry")?, revision)?,
            "importCsv" => {
                let indices: Vec<usize> =
                    serde_json::from_value(req["indices"].clone()).map_err(|_| BAD)?;
                s.pending
                    .as_ref()
                    .ok_or("Выберите CSV ещё раз.")?
                    .apply(&indices, &mut next.vault)?;
            }
            "hostLan" => {
                let devices = Default::default();
                start_host = Some(lan::Host::start(&devices)?);
                next.lan = Some(lan::Link::Host {
                    id: crypto::id()?,
                    devices,
                });
            }
            "connectLan" => {
                let (link, _, other) = lan::pair(
                    param(req, "address")?,
                    param(req, "code")?,
                    None,
                    Some(&s.key),
                )?;
                next.vault = next.vault.merge(&other)?;
                next.lan = Some(link);
            }
            "revoke" => {
                let Some(lan::Link::Host { devices, .. }) = &mut next.lan else {
                    return Err(BAD.into());
                };
                devices.remove(param(req, "device")?).ok_or(BAD)?;
                if next.phone.as_deref() == req["device"].as_str() {
                    approval::disable(&self.dir)?;
                    next.phone = None;
                }
            }
            "sync" if next.lan.is_some() => match next.lan.as_ref().ok_or(BAD)? {
                lan::Link::Host { devices, .. } => {
                    if s.host.is_none() {
                        s.host = Some(lan::Host::start(devices)?);
                    }
                    return Ok(self.state());
                }
                lan::Link::Client { address, key } => {
                    next.vault = lan::exchange(*address, key, &s.key, &s.local.vault)?;
                    if next.vault == s.local.vault {
                        return Ok(self.state());
                    }
                }
            },
            "connect" | "sync" => {
                if cmd == "connect" {
                    next.connection = Some(config(req)?);
                }
                let connection = next
                    .connection
                    .as_ref()
                    .ok_or("Сначала подключите WebDAV.")?;
                let server = WebDav::new(connection)?;
                next.vault = sync::reconcile(&server, &s.key, &s.local.vault, cmd == "connect")?;
                if cmd == "sync" && next.vault == s.local.vault {
                    return Ok(self.state());
                }
            }
            "disconnect" => {
                if next.phone.is_some() {
                    approval::disable(&self.dir)?;
                    next.phone = None;
                }
                next.connection = None;
                next.lan = None;
            }
            _ => unreachable!(),
        }
        storage::write(&path, &s.key.seal(LOCAL, &next)?, false)?;
        if cmd == "disconnect" || cmd == "hostLan" {
            s.host = start_host;
        }
        if cmd == "importCsv" {
            s.pending = None;
        }
        if cmd == "revoke" {
            if let Some(host) = &s.host {
                host.revoke(param(req, "device")?);
            }
        }
        s.local = next;
        if cmd != "sync" {
            s.active = Instant::now();
        }
        Ok(self.state())
    }
}

#[cfg(test)]
mod tests;

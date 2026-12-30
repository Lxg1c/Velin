//! Opt-in desktop unlock. The locked host only retains a Noise channel
//! credential and an encrypted envelope. A different subkey opens the
//! envelope. It is released over a fresh, QR-bound Noise session by Android.
use super::{connect, Host, Link, Packet, Secret, BASE32_NOPAD};
use crate::{
    crypto::{self, Key},
    storage, Result,
};
use ring::hkdf;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const ENVELOPE: &[u8; 8] = b"VAPPROV1";
const FILE: &str = "approval.bin";
const LIFE: Duration = Duration::from_secs(90);
pub const INVALID: &str = "Не удалось подтвердить вход. Используйте мастер-пароль.";
pub const EXPIRED: &str = "Запрос завершён. Откройте новый QR-код.";
const CHANNEL: &[u8] = b"Velin / phone unlock / channel / v1";
const WRAP: &[u8] = b"Velin / phone unlock / wrapping / v1";
const SESSION: &[u8] = b"Velin / phone unlock / request / v1";

fn derive(secret: &Secret, label: &[u8], context: &[u8]) -> Result<Secret> {
    let alg = hkdf::HKDF_SHA256;
    let prk = hkdf::Salt::new(alg, b"Velin unlock v1").extract(&secret.0);
    let mut out = Secret([0; 32]);
    prk.expand(&[label, context], alg)
        .map_err(|_| INVALID)?
        .fill(&mut out.0)
        .map_err(|_| INVALID)?;
    Ok(out)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    channel: Secret,
    envelope: Vec<u8>,
}

fn read(dir: &Path) -> Result<Settings> {
    let path = dir.join(FILE);
    if fs::metadata(&path).map_err(|_| INVALID)?.len() > 2048 {
        return Err(INVALID.into());
    }
    let bytes = Zeroizing::new(storage::read(&path)?);
    let settings: Settings = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    if !settings.envelope.starts_with(ENVELOPE) || settings.envelope.len() < 64 {
        return Err(INVALID.into());
    }
    Ok(settings)
}

pub fn available(dir: &Path) -> bool {
    read(dir).is_ok()
}

pub fn disable(dir: &Path) -> Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Не удалось отключить вход через телефон. Проверьте права на файл.".into()),
    }
}

pub fn enable(dir: &Path, link: Option<&Link>, id: &str, vault: &Key) -> Result<()> {
    let Some(Link::Host { devices, .. }) = link else {
        return Err(INVALID.into());
    };
    let device = devices.get(id).ok_or(INVALID)?;
    let channel = derive(device, CHANNEL, &[])?;
    let wrapping = derive(device, WRAP, vault.salt())?;
    let key = Key::with_material(crypto::random()?, &wrapping.0)?;
    let envelope = key.seal(ENVELOPE, &**vault.material())?;
    let encoded =
        Zeroizing::new(serde_json::to_vec(&Settings { channel, envelope }).map_err(|_| INVALID)?);
    storage::write(&dir.join(FILE), &encoded, false)
}

pub struct Waiting {
    host: Host,
    until: Instant,
    settings: Settings,
    #[cfg(test)]
    pub payload: String,
}

impl Waiting {
    pub fn begin(dir: &Path, address: Option<&str>) -> Result<(Self, Value)> {
        let settings = read(dir)?;
        let host = Host::start(&Default::default())?;
        let ip = host.address(address)?;
        let nonce = BASE32_NOPAD.encode(&crypto::random::<16>()?);
        let payload = format!("velin:unlock:1:{ip}:{nonce}");
        let session = derive(&settings.channel, SESSION, payload.as_bytes())?;
        host.allow(&session.id(), session);
        let qr = Host::qr(&payload)?;
        let result = json!({"address":ip,"addresses":host.ips,"remaining":LIFE.as_secs(),"qr":qr});
        Ok((
            Self {
                host,
                settings,
                until: Instant::now() + LIFE,
                #[cfg(test)]
                payload,
            },
            result,
        ))
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.until
    }

    #[cfg(test)]
    pub fn timeout(&mut self) {
        self.until = Instant::now();
    }

    pub fn next(&mut self) -> Option<Packet> {
        self.host.next()
    }

    pub(crate) fn verify(&self, local: &crate::Local) -> Result<()> {
        use subtle::ConstantTimeEq;
        let Some(Link::Host { devices, .. }) = &local.lan else {
            return Err(INVALID.into());
        };
        let device = devices
            .get(local.phone.as_ref().ok_or(INVALID)?)
            .ok_or(INVALID)?;
        let channel = derive(device, CHANNEL, &[])?;
        if self.expired() || !bool::from(channel.0.ct_eq(&self.settings.channel.0)) {
            return Err(INVALID.into());
        }
        Ok(())
    }

    pub fn open(&self, packet: &Packet, bytes: &[u8]) -> Result<Key> {
        if self.expired() || packet.registration || packet.data.len() != 32 {
            return Err(INVALID.into());
        }
        let envelope = &self.settings.envelope;
        let salt = envelope[8..24].try_into().map_err(|_| INVALID)?;
        let wrap = Key::with_material(salt, &packet.data)?;
        let secret: Secret = wrap.open(ENVELOPE, envelope).map_err(|_| INVALID)?;
        Key::from_device(&secret.0, bytes)
    }
}

/// Called by the native Android bridge after an authenticated Keystore operation.
pub fn approve(link: Option<&Link>, qr: &str, vault: &Key) -> Result<()> {
    let Some(Link::Client { address, key }) = link else {
        return Err(INVALID.into());
    };
    let prefix = format!("velin:unlock:1:{address}:");
    let nonce = qr
        .strip_prefix(&prefix)
        .ok_or("QR-код не соответствует привязанному компьютеру.")?;
    if nonce.len() != 26
        || BASE32_NOPAD
            .decode(nonce.as_bytes())
            .map_err(|_| INVALID)?
            .len()
            != 16
    {
        return Err(INVALID.into());
    }
    let channel = derive(key, CHANNEL, &[])?;
    let session = derive(&channel, SESSION, qr.as_bytes())?;
    let mut wire = connect(*address, &session).map_err(|_| INVALID)?;
    let wrapping = derive(key, WRAP, vault.salt())?;
    wire.send(&wrapping.0)?;
    if wire.receive()?.as_slice() != b"accepted" {
        return Err(INVALID.into());
    }
    Ok(())
}

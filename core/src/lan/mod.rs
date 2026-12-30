pub(crate) mod approval;
mod wire;
use crate::{
    crypto::{self, Key, VAULT},
    model::Vault,
    Result,
};
use data_encoding::BASE32_NOPAD;
use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use wire::Wire;
use zeroize::{ZeroizeOnDrop, Zeroizing};

const PORT: u16 = 47631;
const PAIR: &[u8; 8] = b"VPAIR001";
const BAD_CODE: &str = "Проверьте код привязки или создайте новый на основном устройстве.";
const OFFLINE: &str =
    "Нет связи с Velin. Проверьте IP, общую сеть и разблокировку обоих устройств.";
const INVALID: &str = "Укажите локальный IPv4-адрес основного устройства.";
const LIFE: Duration = Duration::from_secs(300);

#[derive(Clone, Serialize, Deserialize, ZeroizeOnDrop)]
pub struct Secret([u8; 32]);

impl Secret {
    fn from_code(input: &str) -> Result<Self> {
        let code = Zeroizing::new(
            input
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .collect::<String>()
                .to_ascii_uppercase(),
        );
        if code.len() != 26 {
            return Err(BAD_CODE.into());
        }
        let bytes = Zeroizing::new(BASE32_NOPAD.decode(code.as_bytes()).map_err(|_| BAD_CODE)?);
        if bytes.len() != 16 {
            return Err(BAD_CODE.into());
        }
        Ok(Self(Sha256::digest(&*bytes).into()))
    }
    fn id(&self) -> String {
        data_encoding::HEXLOWER.encode(&Sha256::digest(self.0)[..16])
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub enum Link {
    Host {
        id: String,
        devices: BTreeMap<String, Secret>,
    },
    Client {
        address: Ipv4Addr,
        key: Secret,
    },
}

fn private(ip: Ipv4Addr) -> bool {
    ip.is_private() || (cfg!(test) && ip.is_loopback())
}

#[cfg(not(test))]
fn addresses() -> Vec<Ipv4Addr> {
    let mut list = Vec::new();
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            if let IpAddr::V4(ip) = iface.ip() {
                if private(ip) && !list.contains(&ip) {
                    list.push(ip)
                }
            }
        }
    }
    // Prefer typical home LANs over virtual adapters.
    list.sort_by_key(|ip| {
        if ip.octets()[..2] == [192, 168] {
            0
        } else if ip.octets()[0] == 10 {
            1
        } else {
            2
        }
    });
    list
}
#[cfg(test)]
fn addresses() -> Vec<Ipv4Addr> {
    vec![Ipv4Addr::LOCALHOST]
}

impl Link {
    pub fn status(&self, host: Option<&Host>) -> Value {
        match self {
            Self::Host { id, devices } => {
                let ips = host.map(|h| h.ips.as_slice()).unwrap_or_default();
                json!({"mode":"host","device":id,"devices":devices.keys().collect::<Vec<_>>(),
                    "addresses":ips,"url":ips.first().map(ToString::to_string).unwrap_or_default(),
                    "pairing":host.is_some_and(|h|h.invitation.as_ref().is_some_and(|i|i.until>Instant::now()))})
            }
            Self::Client { address, key } => json!({"mode":"lan","device":key.id(),"url":address}),
        }
    }
}

fn connect(ip: Ipv4Addr, key: &Secret) -> Result<Wire> {
    if !private(ip) {
        return Err(INVALID.into());
    }
    let socket = TcpStream::connect_timeout(&(ip, PORT).into(), Duration::from_secs(4))
        .map_err(|_| OFFLINE)?;
    Wire::open(socket, key, true)
}

// A new device must demonstrate possession of the vault key before it
// receives a permanent spot on the host's device list.
pub fn pair(
    address: &str,
    code: &str,
    master: Option<&str>,
    existing: Option<&Key>,
) -> Result<(Link, Option<Key>, Vault)> {
    let address = address.trim().parse::<Ipv4Addr>().map_err(|_| INVALID)?;
    let invite = Secret::from_code(code)?;
    let mut wire = connect(address, &invite)?;
    wire.send(&[])?;
    let bytes = wire.receive()?;
    let derived = master
        .map(|phrase| Key::from_file(phrase, &bytes))
        .transpose()?;
    let key = derived.as_ref().or(existing).ok_or(BAD_CODE)?;
    let vault: Vault = key.open(VAULT, &bytes)?;
    vault.validate()?;
    let device = Secret(crypto::random()?);
    wire.send(&key.seal(PAIR, &(invite.id(), &device))?)?;
    if wire.receive()?.as_slice() != b"accepted" {
        return Err(BAD_CODE.into());
    }
    Ok((
        Link::Client {
            address,
            key: device,
        },
        derived,
        vault,
    ))
}

pub fn exchange(address: Ipv4Addr, client: &Secret, key: &Key, local: &Vault) -> Result<Vault> {
    let mut wire = connect(address, client)?;
    wire.send(&key.seal(VAULT, local)?)?;
    let other: Vault = key.open(VAULT, &wire.receive()?)?;
    other.validate()?;
    local.merge(&other)
}

struct Invitation {
    id: String,
    until: Instant,
    claimed: bool,
}
type Keys = Arc<Mutex<BTreeMap<String, Secret>>>;
pub struct Packet {
    pub id: String,
    pub data: Zeroizing<Vec<u8>>,
    pub reply: SyncSender<Vec<u8>>,
    pub registration: bool,
}

fn handle(mut stream: TcpStream, keys: Keys, send: SyncSender<Packet>) -> Result<()> {
    // On Windows an accepted socket inherits nonblocking mode from its listener.
    stream.set_nonblocking(false).map_err(|_| OFFLINE)?;
    let id = wire::identify(&mut stream)?;
    let key = keys
        .lock()
        .map_err(|_| OFFLINE)?
        .get(&id)
        .cloned()
        .ok_or(BAD_CODE)?;
    let mut wire = Wire::open(stream, &key, false)?;
    drop(key);
    let mut data = wire.receive()?;
    let enrolling = data.is_empty();
    for registration in [false, true] {
        let (reply, rx) = mpsc::sync_channel(1);
        send.try_send(Packet {
            id: id.clone(),
            data,
            reply,
            registration,
        })
        .map_err(|_| OFFLINE)?;
        let response = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| OFFLINE)?;
        wire.send(&response)?;
        if !enrolling || registration {
            break;
        }
        data = wire.receive()?;
    }
    Ok(())
}

pub struct Host {
    ips: Vec<Ipv4Addr>,
    keys: Keys,
    invitation: Option<Invitation>,
    mailbox: Receiver<Packet>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Ok(mut keys) = self.keys.lock() {
            keys.clear();
        }
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

impl Host {
    pub fn start(devices: &BTreeMap<String, Secret>) -> Result<Self> {
        let mut ips = Vec::new();
        let mut sockets = Vec::new();
        for ip in addresses() {
            if let Ok(s) = TcpListener::bind((ip, PORT)) {
                if s.set_nonblocking(true).is_ok() {
                    ips.push(ip);
                    sockets.push(s);
                }
            }
        }
        if sockets.is_empty() {
            return Err("Нет доступного IPv4-адреса в локальной сети или занят порт 47631.".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let keys = Arc::new(Mutex::new(devices.clone()));
        let allowed = keys.clone();
        let (send, mailbox) = mpsc::sync_channel(4);
        let worker = thread::Builder::new()
            .name("velin-lan".into())
            .spawn(move || {
                let count = Arc::new(AtomicUsize::new(0));
                while !done.load(Ordering::Acquire) {
                    for socket in &sockets {
                        if count.load(Ordering::Acquire) >= 4 {
                            break;
                        }
                        if let Ok((stream, peer)) = socket.accept() {
                            if !matches!(peer.ip(),IpAddr::V4(ip) if private(ip)) {
                                continue;
                            }
                            let (counter, keys, queue) =
                                (count.clone(), allowed.clone(), send.clone());
                            counter.fetch_add(1, Ordering::AcqRel);
                            if thread::Builder::new()
                                .spawn(move || {
                                    let _ = handle(stream, keys, queue);
                                    counter.fetch_sub(1, Ordering::AcqRel);
                                })
                                .is_err()
                            {
                                count.fetch_sub(1, Ordering::AcqRel);
                            }
                        }
                    }
                    thread::park_timeout(Duration::from_millis(120));
                }
            })
            .map_err(|_| OFFLINE)?;
        Ok(Self {
            ips,
            keys,
            invitation: None,
            mailbox,
            stop,
            worker: Some(worker),
        })
    }

    pub fn allow(&self, id: &str, key: Secret) {
        if let Ok(mut keys) = self.keys.lock() {
            keys.insert(id.to_owned(), key);
        }
    }
    pub fn revoke(&self, id: &str) {
        if let Ok(mut keys) = self.keys.lock() {
            keys.remove(id);
        }
    }
    pub fn cancel(&mut self) {
        if let Some(inv) = self.invitation.take() {
            self.revoke(&inv.id);
        }
    }
    fn address(&self, address: Option<&str>) -> Result<Ipv4Addr> {
        if let Some(value) = address {
            value
                .parse()
                .ok()
                .filter(|ip| self.ips.contains(ip))
                .ok_or_else(|| INVALID.into())
        } else {
            Ok(self.ips[0])
        }
    }

    fn qr(payload: &str) -> Result<Vec<String>> {
        let qr = QrCode::new(payload.as_bytes()).map_err(|_| "Не удалось создать QR-код.")?;
        let size = qr.width() + 8;
        let rows: Vec<String> = (0..size)
            .map(|y| {
                (0..size)
                    .map(|x| {
                        if x >= 4
                            && y >= 4
                            && x < size - 4
                            && y < size - 4
                            && qr[(x - 4, y - 4)] == Color::Dark
                        {
                            '1'
                        } else {
                            '0'
                        }
                    })
                    .collect()
            })
            .collect();
        Ok(rows)
    }

    pub fn invite(&mut self, address: Option<&str>) -> Result<Value> {
        self.cancel();
        let ip = self.address(address)?;
        let code = Zeroizing::new(BASE32_NOPAD.encode(&*Zeroizing::new(crypto::random::<16>()?)));
        let secret = Secret::from_code(&code)?;
        let id = secret.id();
        let payload = Zeroizing::new(format!("velin:1:{ip}:{}", *code));
        let rows = Self::qr(&payload)?;
        let grouped = code
            .as_bytes()
            .chunks(5)
            .map(|c| String::from_utf8_lossy(c))
            .collect::<Vec<_>>()
            .join("-");
        self.allow(&id, secret);
        self.invitation = Some(Invitation {
            id,
            until: Instant::now() + LIFE,
            claimed: false,
        });
        Ok(json!({"address":ip,"code":grouped,"expiresIn":LIFE.as_secs(),"qr":rows}))
    }

    pub fn next(&mut self) -> Option<Packet> {
        if self
            .invitation
            .as_ref()
            .is_some_and(|i| Instant::now() >= i.until)
        {
            self.cancel();
        }
        self.mailbox.try_recv().ok()
    }

    pub fn accept(
        &mut self,
        packet: &Packet,
        key: &Key,
        vault: &mut Vault,
        devices: &mut BTreeMap<String, Secret>,
    ) -> Result<(Vec<u8>, bool)> {
        if let Some(inv) = self.invitation.as_mut().filter(|i| i.id == packet.id) {
            if packet.data.is_empty() && !packet.registration && !inv.claimed && devices.len() < 32
            {
                inv.claimed = true;
                self.revoke(&packet.id);
                return Ok((key.seal(VAULT, vault)?, false));
            }
            if packet.registration && inv.claimed {
                let (challenge, device): (String, Secret) = key.open(PAIR, &packet.data)?;
                if challenge != packet.id {
                    return Err(BAD_CODE.into());
                }
                devices.insert(device.id(), device);
                self.cancel();
                return Ok((b"accepted".to_vec(), true));
            }
            return Err(BAD_CODE.into());
        }
        if !devices.contains_key(&packet.id) || packet.registration {
            return Err(BAD_CODE.into());
        }
        let other: Vault = key.open(VAULT, &packet.data)?;
        other.validate()?;
        let merged = vault.merge(&other)?;
        let changed = &merged != vault;
        *vault = merged;
        Ok((key.seal(VAULT, vault)?, changed))
    }
}

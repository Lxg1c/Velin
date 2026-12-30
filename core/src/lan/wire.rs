//! Length-framed, mutually authenticated Noise transport. Only the routing
//! identifier and framing are public. No application data in the handshake.
use super::{Secret, BAD_CODE, OFFLINE};
use crate::{crypto::MAX_FILE, Result};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const CHUNK: usize = 60 * 1024;
const TIMEOUT: Duration = Duration::from_secs(12);

pub struct Wire {
    socket: TcpStream,
    transport: snow::TransportState,
}

fn get(socket: &mut TcpStream, mut buffer: &mut [u8], end: Instant) -> Result<()> {
    while !buffer.is_empty() {
        let left = end.checked_duration_since(Instant::now()).ok_or(OFFLINE)?;
        socket.set_read_timeout(Some(left)).map_err(|_| OFFLINE)?;
        let n = socket.read(buffer).map_err(|_| OFFLINE)?;
        if n == 0 {
            return Err(OFFLINE.into());
        }
        buffer = &mut buffer[n..];
    }
    Ok(())
}

pub fn identify(stream: &mut TcpStream) -> Result<String> {
    let mut id = [0; 32];
    get(stream, &mut id, Instant::now() + Duration::from_secs(3))?;
    if !id.iter().all(u8::is_ascii_hexdigit) {
        return Err(BAD_CODE.into());
    }
    String::from_utf8(id.to_vec()).map_err(|_| BAD_CODE.into())
}

impl Wire {
    pub fn open(mut socket: TcpStream, key: &Secret, client: bool) -> Result<Self> {
        socket
            .set_write_timeout(Some(Duration::from_secs(6)))
            .map_err(|_| OFFLINE)?;
        socket.set_nodelay(true).map_err(|_| OFFLINE)?;
        let id = key.id();
        let context = format!("Velin LAN v1/{id}");
        let builder = snow::Builder::new(PATTERN.parse().map_err(|_| BAD_CODE)?)
            .prologue(context.as_bytes())
            .map_err(|_| BAD_CODE)?
            .psk(0, &key.0)
            .map_err(|_| BAD_CODE)?;
        let mut state = if client {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(|_| BAD_CODE)?;
        if client {
            socket.write_all(id.as_bytes()).map_err(|_| OFFLINE)?;
        }
        let mut buf = [0; 64];
        // NNpsk0 sends one ephemeral key and a tag in each direction.
        for write in [client, !client] {
            if write {
                let n = state.write_message(&[], &mut buf).map_err(|_| BAD_CODE)?;
                socket.write_all(&buf[..n]).map_err(|_| OFFLINE)?;
            } else {
                get(
                    &mut socket,
                    &mut buf[..48],
                    Instant::now() + Duration::from_secs(5),
                )
                .map_err(|_| BAD_CODE)?;
                state
                    .read_message(&buf[..48], &mut [])
                    .map_err(|_| BAD_CODE)?;
            }
        }
        let transport = state.into_transport_mode().map_err(|_| BAD_CODE)?;
        Ok(Self { socket, transport })
    }

    pub fn send(&mut self, data: &[u8]) -> Result<()> {
        if data.len() > MAX_FILE {
            return Err(crate::crypto::TOO_BIG.into());
        }
        let mut frame = vec![0; CHUNK + 16];
        let length = (data.len() as u32).to_be_bytes();
        for part in std::iter::once(&length[..]).chain(data.chunks(CHUNK)) {
            let n = self
                .transport
                .write_message(part, &mut frame)
                .map_err(|_| OFFLINE)?;
            self.socket.write_all(&frame[..n]).map_err(|_| OFFLINE)?;
        }
        Ok(())
    }

    pub fn receive(&mut self) -> Result<Zeroizing<Vec<u8>>> {
        let deadline = Instant::now() + TIMEOUT;
        let mut frame = vec![0; CHUNK + 16];
        let mut length = [0; 4];
        get(&mut self.socket, &mut frame[..20], deadline)?;
        self.transport
            .read_message(&frame[..20], &mut length)
            .map_err(|_| OFFLINE)?;
        let n = u32::from_be_bytes(length) as usize;
        if n > MAX_FILE {
            return Err(crate::crypto::TOO_BIG.into());
        }
        let mut out = Zeroizing::new(vec![0; n]);
        for part in out.chunks_mut(CHUNK) {
            let buf = &mut frame[..part.len() + 16];
            get(&mut self.socket, buf, deadline)?;
            self.transport
                .read_message(buf, part)
                .map_err(|_| OFFLINE)?;
        }
        Ok(out)
    }
}

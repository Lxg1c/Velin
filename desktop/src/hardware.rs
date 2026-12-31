//! Optional local YubiKey unlock. Only the public challenge reaches the command
//! line. Never program a slot, take a path from the renderer, or log output.
use data_encoding::{HEXLOWER, HEXLOWER_PERMISSIVE};
use ring::{aead, hkdf};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"VYUBI001";
const HEADER: usize = 8 + 1 + 32 + 12;
const LENGTH: usize = HEADER + 32 + 16;
const FAILED: &str = "Не удалось открыть ключ. Проверьте YubiKey и слот Challenge-Response.";
const DISK: &str = "Не удалось изменить настройку YubiKey.";
const MISSING: &str = "Установите YubiKey Manager CLI (ykman) в стандартный каталог.";
type Secret = Zeroizing<[u8; 32]>;
type Response = Zeroizing<[u8; 20]>;
type Result<T> = std::result::Result<T, String>;

fn tool() -> Option<PathBuf> {
    #[cfg(windows)]
    let paths = [
        r"C:\Program Files\Yubico\YubiKey Manager CLI\ykman.exe",
        r"C:\Program Files (x86)\Yubico\YubiKey Manager CLI\ykman.exe",
    ];
    #[cfg(target_os = "macos")]
    let paths = ["/opt/homebrew/bin/ykman", "/usr/local/bin/ykman"];
    paths.into_iter().map(PathBuf::from).find(|p| p.is_file())
}

pub fn available() -> bool {
    tool().is_some()
}

fn path(dir: &Path) -> PathBuf {
    dir.join("yubikey.bin")
}

pub fn enabled(dir: &Path) -> bool {
    path(dir).is_file()
}

fn decode(bytes: &[u8]) -> Result<Response> {
    let raw = bytes.trim_ascii();
    if raw.len() != 40 {
        return Err(FAILED.into());
    }
    let mut secret = Zeroizing::new([0; 20]);
    HEXLOWER_PERMISSIVE
        .decode_mut(raw, &mut *secret)
        .map_err(|_| FAILED)?;
    Ok(secret)
}

fn challenge(slot: u8, input: &[u8], current: &dyn Fn() -> bool) -> Result<Response> {
    let binary = tool().ok_or(MISSING)?;
    let mut command = Command::new(&binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .current_dir(binary.parent().ok_or(MISSING)?)
        .args([
            "otp",
            "calculate",
            &slot.to_string(),
            &HEXLOWER.encode(input),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| MISSING)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() && current() => break,
            Ok(None) if current() && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(75));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(FAILED.into());
            }
        }
    }
    let mut bytes = Zeroizing::new([0u8; 64]);
    let mut stdout = child.stdout.take().ok_or(FAILED)?;
    let mut used = 0;
    while used < bytes.len() {
        let n = stdout.read(&mut bytes[used..]).map_err(|_| FAILED)?;
        if n == 0 {
            break;
        }
        used += n;
    }
    decode(&bytes[..used])
}

fn wrapping_key(response: &Response, challenge: &[u8]) -> Result<aead::LessSafeKey> {
    let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, challenge);
    let prk = salt.extract(response.as_ref());
    let okm = prk
        .expand(&[b"Velin/YubiKey/v1"], &aead::CHACHA20_POLY1305)
        .map_err(|_| FAILED)?;
    Ok(aead::LessSafeKey::new(aead::UnboundKey::from(okm)))
}

fn nonce(header: &[u8]) -> aead::Nonce {
    aead::Nonce::assume_unique_for_key(header[41..HEADER].try_into().unwrap())
}

fn wrap(
    slot: u8,
    material: &[u8; 32],
    ask: impl FnOnce(u8, &[u8]) -> Result<Response>,
) -> Result<Vec<u8>> {
    if !matches!(slot, 1 | 2) {
        return Err(FAILED.into());
    }
    let mut data = vec![0u8; LENGTH];
    data[..8].copy_from_slice(MAGIC);
    data[8] = slot;
    getrandom::fill(&mut data[9..HEADER]).map_err(|_| FAILED)?;
    let (header, payload) = data.split_at_mut(HEADER);
    let response = ask(slot, &header[9..41])?;
    let key = wrapping_key(&response, &header[9..41])?;
    let mut body = Zeroizing::new(*material);
    let tag = key
        .seal_in_place_separate_tag(nonce(header), aead::Aad::from(&*header), &mut *body)
        .map_err(|_| FAILED)?;
    payload[..32].copy_from_slice(&*body);
    payload[32..].copy_from_slice(tag.as_ref());
    Ok(data)
}

fn unwrap_key(data: &[u8], ask: impl FnOnce(u8, &[u8]) -> Result<Response>) -> Result<Secret> {
    if data.len() != LENGTH || &data[..8] != MAGIC || !matches!(data[8], 1 | 2) {
        return Err(FAILED.into());
    }
    let (header, payload) = data.split_at(HEADER);
    let response = ask(header[8], &header[9..41])?;
    let key = wrapping_key(&response, &header[9..41])?;
    let mut body = Zeroizing::new(payload.to_vec());
    let plain = key
        .open_in_place(nonce(header), aead::Aad::from(header), body.as_mut_slice())
        .map_err(|_| FAILED)?;
    let mut secret = Zeroizing::new([0; 32]);
    secret.copy_from_slice(plain);
    Ok(secret)
}

pub fn enable(dir: &Path, slot: u8, material: &[u8; 32], current: &dyn Fn() -> bool) -> Result<()> {
    let bytes = wrap(slot, material, |slot, input| {
        challenge(slot, input, current)
    })?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| DISK)?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| DISK)?;
    if !current() {
        return Err(FAILED.into());
    }
    file.persist_noclobber(path(dir)).map_err(|_| DISK)?;
    Ok(())
}

pub fn unlock(dir: &Path, current: &dyn Fn() -> bool) -> Result<Secret> {
    let mut bytes = Vec::new();
    fs::File::open(path(dir))
        .and_then(|f| f.take(LENGTH as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| FAILED)?;
    unwrap_key(&bytes, |slot, input| challenge(slot, input, current))
}

pub fn disable(dir: &Path) -> Result<()> {
    fs::remove_file(path(dir)).map_err(|_| DISK.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_accepts_only_the_expected_response_and_authenticates_the_record() {
        let ask = |slot: u8, input: &[u8]| {
            assert_eq!(slot, 2);
            assert_eq!(input.len(), 32);
            Ok(Zeroizing::new([4; 20]))
        };
        assert!(wrap(0, &[7; 32], ask).is_err());
        let mut data = wrap(2, &[7; 32], ask).unwrap();
        assert!(!data.windows(32).any(|s| s == [7; 32]));
        assert_eq!(*unwrap_key(&data, ask).unwrap(), [7; 32]);
        assert!(unwrap_key(&data, |_, _| Ok(Zeroizing::new([3; 20]))).is_err());
        assert!(unwrap_key(&data[..30], ask).is_err());
        data[HEADER] ^= 1;
        assert!(unwrap_key(&data, ask).is_err());
        assert!(decode(b"123456").is_err());
        assert!(decode(b"0123456789ABCDEF0123456789ABCDEF01234567\r\n").is_ok());
    }
}

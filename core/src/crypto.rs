use crate::Result;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{
    aead::{AeadInPlace, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use serde::{de::DeserializeOwned, Serialize};
use zeroize::Zeroizing;

pub const MAX_FILE: usize = 8 * 1024 * 1024;
pub const VAULT: &[u8; 8] = b"VELIN001";
pub const LOCAL: &[u8; 8] = b"VLOCAL01";
const HEADER: usize = 8 + 16 + 24;
const INVALID: &str = "Неверная мастер-фраза или повреждённый файл.";
pub const TOO_BIG: &str = "Превышен лимит хранилища в 8 МиБ.";

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut value = [0; N];
    getrandom::fill(&mut value).map_err(|_| "Системный генератор случайных чисел недоступен.")?;
    Ok(value)
}

pub fn id() -> Result<String> {
    Ok(format!("{:032x}", u128::from_be_bytes(random()?)))
}

pub fn password() -> Result<String> {
    // Exactly 64 symbols. Each byte supplies six unbiased bits.
    const ALPHABET: &[u8; 64] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&?";
    let bytes = Zeroizing::new(random::<24>()?);
    Ok(bytes
        .iter()
        .map(|b| ALPHABET[(b & 63) as usize] as char)
        .collect())
}

pub struct Key {
    salt: [u8; 16],
    bytes: Zeroizing<[u8; 32]>,
}

impl Key {
    pub fn derive(master: &str, salt: [u8; 16]) -> Result<Self> {
        if master.trim().is_empty() || master.len() > 4096 {
            return Err("Введите непустой мастер-пароль до 4096 байт.".into());
        }
        let params = Params::new(65536, 3, 4, Some(32)).map_err(|_| "Ошибка параметров Argon2.")?;
        let mut blocks = Zeroizing::new(vec![Block::default(); params.block_count()]);
        let mut bytes = Zeroizing::new([0; 32]);
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        argon
            .hash_password_into_with_memory(master.as_bytes(), &salt, &mut *bytes, &mut *blocks)
            .map_err(|_| "Не удалось получить ключ хранилища.")?;
        Ok(Self { salt, bytes })
    }

    pub fn from_file(master: &str, file: &[u8]) -> Result<Self> {
        Self::derive(master, Self::file_salt(file)?)
    }

    fn file_salt(file: &[u8]) -> Result<[u8; 16]> {
        if !(HEADER + 16..=MAX_FILE).contains(&file.len())
            || (&file[..8] != VAULT && &file[..8] != LOCAL)
        {
            return Err("Неизвестный формат или размер файла Velin.".into());
        }
        file[8..24].try_into().map_err(|_| INVALID.into())
    }

    pub fn from_device(material: &[u8], file: &[u8]) -> Result<Self> {
        Self::with_material(Self::file_salt(file)?, material)
    }

    pub fn with_material(salt: [u8; 16], material: &[u8]) -> Result<Self> {
        let mut bytes = Zeroizing::new([0; 32]);
        if material.len() != bytes.len() {
            return Err(INVALID.into());
        }
        bytes.copy_from_slice(material);
        Ok(Self { salt, bytes })
    }

    pub fn material(&self) -> &Zeroizing<[u8; 32]> {
        &self.bytes
    }

    pub fn salt(&self) -> &[u8; 16] {
        &self.salt
    }

    pub fn seal(&self, kind: &[u8; 8], data: &impl Serialize) -> Result<Vec<u8>> {
        let nonce = random::<24>()?;
        let mut out = Vec::from(*kind);
        out.extend(self.salt);
        out.extend(nonce);
        let mut body = Zeroizing::new(serde_json::to_vec(data).map_err(|_| "Ошибка сохранения.")?);
        if body.len() + HEADER + 16 > MAX_FILE {
            return Err(TOO_BIG.into());
        }
        XChaCha20Poly1305::new((&*self.bytes).into())
            .encrypt_in_place(XNonce::from_slice(&nonce), &out, &mut *body)
            .map_err(|_| "Ошибка шифрования.")?;
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn open<T: DeserializeOwned>(&self, kind: &[u8; 8], data: &[u8]) -> Result<T> {
        if !(HEADER + 16..=MAX_FILE).contains(&data.len())
            || &data[..8] != kind
            || data[8..24] != self.salt
        {
            return Err("Файл относится к другому хранилищу или повреждён.".into());
        }
        let mut body = Zeroizing::new(data[HEADER..].to_vec());
        XChaCha20Poly1305::new((&*self.bytes).into())
            .decrypt_in_place(
                XNonce::from_slice(&data[24..HEADER]),
                &data[..HEADER],
                &mut *body,
            )
            .map_err(|_| INVALID)?;
        serde_json::from_slice(&body).map_err(|_| "Не удалось прочитать данные Velin.".into())
    }
}

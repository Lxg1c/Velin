use crate::{
    crypto::{self, Key, MAX_FILE, VAULT},
    model::Vault,
    Result,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use zeroize::{ZeroizeOnDrop, Zeroizing};

const NETWORK: &str = "Нет связи с WebDAV. Проверьте сеть, адрес и сертификат HTTPS.";
const ADDRESS: &str = "Укажите прямой HTTPS-адрес файла без параметров, логина и пароля в URL.";
const MISSING: &str = "На сервере нет файла Velin. Проверьте путь или подключите хранилище заново.";
const RACE: &str = "Файл изменился на другом устройстве. Повторите синхронизацию.";
const ETAG: &str = "Для безопасного обновления нужен WebDAV с поддержкой строгих ETag.";

#[derive(Serialize, Deserialize, Clone, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub url: String,
    pub login: String,
    password: String,
}

impl Connection {
    pub fn new(url: &str, login: &str, password: &str) -> Result<Self> {
        let uri = url::Url::parse(url.trim()).map_err(|_| ADDRESS)?;
        if uri.scheme() != "https"
            || uri.host().is_none()
            || uri.path().ends_with('/')
            || !uri.username().is_empty()
            || uri.password().is_some()
            || uri.query().is_some()
            || uri.fragment().is_some()
            || uri.as_str().len() > 4096
        {
            return Err(ADDRESS.into());
        }
        let login = login.trim();
        if login.is_empty()
            || login.contains(':')
            || password.is_empty()
            || login.len() > 512
            || password.len() > 4096
        {
            return Err("Укажите логин и пароль приложения WebDAV.".into());
        }
        Ok(Self {
            url: uri.into(),
            login: login.to_owned(),
            password: password.to_owned(),
        })
    }
}

pub struct Remote {
    pub bytes: Vec<u8>,
    pub etag: String,
}

pub trait Backend {
    fn get(&self) -> Result<Option<Remote>>;
    fn put(&self, bytes: &[u8], etag: Option<&str>) -> Result<()>;
}

pub struct WebDav {
    client: ureq::Agent,
    url: String,
    auth: Zeroizing<String>,
}

fn error(status: u16) -> String {
    match status {
        401 | 403 => "WebDAV отклонил логин, пароль приложения или права доступа.".into(),
        409 => "Проверьте, что папка WebDAV уже существует.".into(),
        412 => RACE.into(),
        300..=399 => "Нужен прямой адрес WebDAV без перенаправлений.".into(),
        _ => format!("Сервер WebDAV вернул HTTP {status}."),
    }
}

impl WebDav {
    pub fn new(config: &Connection) -> Result<Self> {
        let config = Connection::new(&config.url, &config.login, &config.password)?;
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
            .build();
        let client = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(12)))
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let pair = Zeroizing::new(format!("{}:{}", config.login, config.password));
        let mut auth = Zeroizing::new(String::from("Basic "));
        STANDARD.encode_string(pair.as_bytes(), &mut auth);
        Ok(Self {
            client,
            auth,
            url: config.url.clone(),
        })
    }
}

fn strong_tag(s: &str) -> bool {
    (2..=512).contains(&s.len())
        && s.starts_with('"')
        && s.ends_with('"')
        && s.as_bytes()[1..s.len() - 1]
            .iter()
            .all(|&b| (0x21..=0x7e).contains(&b) && b != b'"')
}

impl Backend for WebDav {
    fn get(&self) -> Result<Option<Remote>> {
        let mut response = self
            .client
            .get(&self.url)
            .header("Authorization", self.auth.as_str())
            .header("Cache-Control", "no-cache")
            .call()
            .map_err(|_| NETWORK)?;
        match response.status().as_u16() {
            404 => Ok(None),
            200 => {
                let etag = response
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .filter(|s| strong_tag(s))
                    .ok_or(ETAG)?
                    .to_owned();
                let bytes = response
                    .body_mut()
                    .with_config()
                    .limit(MAX_FILE as u64 + 1)
                    .read_to_vec()
                    .map_err(|_| "Не удалось получить файл WebDAV до 8 МиБ.")?;
                if bytes.len() > MAX_FILE {
                    return Err(crypto::TOO_BIG.into());
                }
                Ok(Some(Remote { bytes, etag }))
            }
            status => Err(error(status)),
        }
    }

    fn put(&self, bytes: &[u8], etag: Option<&str>) -> Result<()> {
        let mut req = self
            .client
            .put(&self.url)
            .header("Authorization", self.auth.as_str())
            .header("Content-Type", "application/octet-stream");
        req = match etag {
            Some(tag) if strong_tag(tag) => req.header("If-Match", tag),
            Some(_) => return Err(ETAG.into()),
            None => req.header("If-None-Match", "*"),
        };
        let response = req.send(bytes).map_err(|_| NETWORK)?;
        match response.status().as_u16() {
            200 | 201 | 204 => Ok(()),
            status => Err(error(status)),
        }
    }
}

pub fn download(server: &impl Backend, master: &str) -> Result<(Key, Vault)> {
    let source = server.get()?.ok_or(MISSING)?;
    let key = Key::from_file(master, &source.bytes)?;
    let vault: Vault = key.open(VAULT, &source.bytes)?;
    vault.validate()?;
    Ok((key, vault))
}

pub fn reconcile(server: &impl Backend, key: &Key, local: &Vault, first: bool) -> Result<Vault> {
    let Some(remote) = server.get()? else {
        if !first {
            return Err(MISSING.into());
        }
        server.put(&key.seal(VAULT, local)?, None)?;
        // Confirm that the server actually stored the file and exposes a strong ETag.
        let saved = server.get()?.ok_or(MISSING)?;
        let verified: Vault = key.open(VAULT, &saved.bytes)?;
        if &verified != local {
            return Err(RACE.into());
        }
        return Ok(verified);
    };
    let other: Vault = key.open(VAULT, &remote.bytes)?;
    other.validate()?;
    let merged = local.merge(&other)?;
    if merged != other {
        server.put(&key.seal(VAULT, &merged)?, Some(&remote.etag))?;
    }
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_redirect_credentials_and_weak_tags() {
        for url in [
            "http://cloud.com/s",
            "https://secret@a.com/f",
            "https://a.com/f?p=1",
            "https://a.com/f/",
        ] {
            assert!(Connection::new(url, "demo", "test").is_err());
        }
        for tag in ["*", "W/\"weak\"", "\"a\",\"b\"", "missing", ""] {
            assert!(!strong_tag(tag));
        }
        assert!(strong_tag("\"1234A\""));
    }
}

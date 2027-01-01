//! Public release metadata only. This module has no access to the vault engine.
use crate::Result;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ring::signature::{RsaPublicKeyComponents, RSA_PSS_2048_8192_SHA256};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://api.github.com/repos/Lxg1c/Velin/releases?per_page=20";
const DOWNLOAD: &str = "https://github.com/Lxg1c/Velin/releases/download";
const SUMS: &str = "SHA256SUMS.txt";
const SIGNATURE: &str = "Velin-Update.sig";
const PACKAGES: [&str; 3] = [
    "Velin-Setup-x64.exe",
    "Velin-Android.apk",
    "Velin-macOS-universal.dmg",
];
const PACKAGE: &str = if cfg!(target_os = "android") {
    PACKAGES[1]
} else if cfg!(target_os = "macos") {
    PACKAGES[2]
} else {
    PACKAGES[0]
};
const MAX_PACKAGE: u64 = 64 * 1024 * 1024;
const PERIOD: u64 = 12 * 3600;
const RETRY: u64 = 3600;
const NETWORK: &str =
    "Не удалось получить обновление с GitHub. Проверьте подключение и повторите попытку.";
const INVALID: &str = "Обновление не прошло проверку подлинности. Установка отменена.";
const STORAGE: &str = "Не удалось сохранить обновление. Проверьте доступ и свободное место.";
static WORK: Mutex<()> = Mutex::new(());

pub fn package_path(dir: &Path) -> PathBuf {
    dir.join("updates").join(PACKAGE)
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        if (part.len() > 1 && part.starts_with('0')) || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
}

fn newest(list: &[Release]) -> Option<&str> {
    list.iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let tag = r.tag_name.strip_prefix('v')?;
            Some((version(tag)?, tag))
        })
        .max_by_key(|(numbers, _)| *numbers)
        .map(|(_, tag)| tag)
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: String,
    checksums: String,
    signature: String,
}

impl Manifest {
    fn hash(&self, package: &str) -> Result<String> {
        let key = STANDARD
            .decode(include_str!("update-key.txt").trim())
            .map_err(|_| INVALID)?;
        let signature = STANDARD.decode(&self.signature).map_err(|_| INVALID)?;
        let signed = format!("Velin update v1\nv{}\n{}", self.version, self.checksums);
        RsaPublicKeyComponents {
            n: key.as_slice(),
            e: &[1u8, 0, 1][..],
        }
        .verify(&RSA_PSS_2048_8192_SHA256, signed.as_bytes(), &signature)
        .map_err(|_| INVALID)?;
        checksum(&self.checksums, package)
    }
}

fn checksum(sums: &str, package: &str) -> Result<String> {
    let mut lines = sums.lines();
    let mut selected = None;
    for name in PACKAGES {
        let (hash, file) = lines
            .next()
            .and_then(|line| line.split_once("  "))
            .ok_or(INVALID)?;
        if file != name || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(INVALID.into());
        }
        if file == package {
            selected = Some(hash.to_ascii_lowercase());
        }
    }
    if lines.next().is_some() {
        return Err(INVALID.into());
    }
    selected.ok_or_else(|| INVALID.into())
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let file = File::open(path).map_err(|_| STORAGE)?;
    serde_json::from_reader(file.take(8192)).map_err(|_| INVALID.into())
}

fn persist(file: NamedTempFile, path: &Path) -> Result<()> {
    file.as_file().sync_all().map_err(|_| STORAGE)?;
    file.persist(path).map_err(|_| STORAGE)?;
    Ok(())
}

fn save(dir: &Path, name: &str, data: &impl Serialize) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(dir).map_err(|_| STORAGE)?;
    serde_json::to_writer(&mut tmp, data).map_err(|_| STORAGE)?;
    persist(tmp, &dir.join(name))
}

fn digest(source: impl Read, mut copy: impl Write) -> Result<String> {
    let mut h = Sha256::new();
    let mut buf = [0; 16384];
    let mut total = 0u64;
    let mut reader = source.take(MAX_PACKAGE + 1);
    loop {
        let n = reader.read(&mut buf).map_err(|_| NETWORK)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_PACKAGE {
            return Err(INVALID.into());
        }
        h.update(&buf[..n]);
        copy.write_all(&buf[..n]).map_err(|_| STORAGE)?;
    }
    if total == 0 {
        return Err(INVALID.into());
    }
    Ok(format!("{:x}", h.finalize()))
}

fn staged(dir: &Path, expected: Option<&str>) -> Result<String> {
    let manifest: Manifest = read(&dir.join("updates/ready.json"))?;
    if expected.is_some_and(|v| v != manifest.version)
        || version(&manifest.version).ok_or(INVALID)? <= version(VERSION).ok_or(INVALID)?
    {
        return Err(INVALID.into());
    }
    let wanted = manifest.hash(PACKAGE)?;
    let path = package_path(dir);
    if !path.symlink_metadata().is_ok_and(|m| m.is_file())
        || digest(File::open(path).map_err(|_| INVALID)?, std::io::sink())? != wanted
    {
        return Err(INVALID.into());
    }
    Ok(manifest.version)
}

/// Re-check signature, version and package bytes immediately before OS handoff.
pub fn verified_package(dir: &Path, expected: &str) -> Result<PathBuf> {
    let _guard = WORK.lock().map_err(|_| STORAGE)?;
    staged(dir, Some(expected))?;
    Ok(package_path(dir))
}

fn redirected(target: &str) -> bool {
    url::Url::parse(target).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && matches!(
                url.host_str(),
                Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
            )
    })
}

fn fetch(agent: &ureq::Agent, address: &str) -> Result<ureq::Body> {
    let mut url = address.to_owned();
    for step in 0..=1 {
        let response = agent
            .get(&url)
            .header("User-Agent", "Velin-Updater")
            .call()
            .map_err(|_| NETWORK)?;
        match response.status().as_u16() {
            200 => return Ok(response.into_body()),
            301 | 302 | 303 | 307 | 308 if step == 0 && address.starts_with(DOWNLOAD) => {
                let target = response
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .filter(|s| redirected(s))
                    .ok_or(NETWORK)?;
                url = target.to_owned();
            }
            _ => return Err(NETWORK.into()),
        }
    }
    Err(NETWORK.into())
}

fn small(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>> {
    fetch(agent, url)?
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| NETWORK.into())
}

fn client() -> ureq::Agent {
    #[allow(deprecated)] // Same explicitly selected rustls provider as the WebDAV client.
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .into()
}

fn download(folder: &Path, current: [u32; 3]) -> Result<Option<String>> {
    let agent = client();
    let list: Vec<Release> =
        serde_json::from_slice(&small(&agent, RELEASES, 2_097_152)?).map_err(|_| NETWORK)?;
    let latest = newest(&list).ok_or(NETWORK)?;
    if version(latest).ok_or(INVALID)? <= current {
        return Ok(None);
    }
    let base = format!("{DOWNLOAD}/v{latest}");
    let manifest = Manifest {
        version: latest.to_owned(),
        checksums: String::from_utf8(small(&agent, &format!("{base}/{SUMS}"), 1024)?)
            .map_err(|_| INVALID)?,
        signature: STANDARD.encode(small(&agent, &format!("{base}/{SIGNATURE}"), 512)?),
    };
    let wanted = manifest.hash(PACKAGE)?;
    let mut body = fetch(&agent, &format!("{base}/{PACKAGE}"))?;
    let mut tmp = NamedTempFile::new_in(folder).map_err(|_| STORAGE)?;
    if digest(body.as_reader(), &mut tmp)? != wanted {
        return Err(INVALID.into());
    }
    persist(tmp, &folder.join(PACKAGE))?;
    save(folder, "ready.json", &manifest)?;
    Ok(Some(manifest.version))
}

#[derive(Serialize, Deserialize)]
struct Settings {
    automatic: bool,
    checked: u64,
    attempted: u64,
}

impl Settings {
    fn due(&self, now: u64) -> bool {
        self.automatic
            && (now < self.attempted
                || now < self.checked
                || (now - self.checked >= PERIOD && now - self.attempted >= RETRY))
    }
}

/// Called only on a worker separate from the vault. No network request is made
/// when automatic checks are disabled, except an explicit "checkUpdate".
pub fn run(dir: &Path, cmd: &str, enabled: Option<bool>) -> Result<Value> {
    let _guard = WORK.lock().map_err(|_| STORAGE)?;
    let folder = dir.join("updates");
    fs::create_dir_all(&folder).map_err(|_| STORAGE)?;
    let pref = "preferences.json";
    let mut settings: Settings = if folder.join(pref).try_exists().map_err(|_| STORAGE)? {
        read(&folder.join(pref))?
    } else {
        Settings {
            automatic: true,
            checked: 0,
            attempted: 0,
        }
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let check = match (cmd, enabled) {
        ("updateStatus", None) => settings.due(now),
        ("checkUpdate", None) => true,
        ("setAutoUpdate", Some(on)) => {
            settings.automatic = on;
            save(&folder, pref, &settings)?;
            false
        }
        _ => return Err(crate::BAD.into()),
    };
    let mut ready = staged(dir, None).ok();
    let mut failed = settings.attempted > settings.checked;
    if check {
        settings.attempted = now;
        save(&folder, pref, &settings)?;
        let installed = version(VERSION).ok_or(INVALID)?;
        let floor = ready.as_deref().and_then(version).unwrap_or(installed);
        match download(&folder, floor) {
            Ok(new) => {
                if new.is_some() {
                    ready = new;
                }
                settings.checked = now;
                failed = false;
                save(&folder, pref, &settings)?;
            }
            Err(error) if cmd == "checkUpdate" => return Err(error),
            Err(_) => failed = true,
        }
    }
    Ok(
        json!({"version":VERSION,"automatic":settings.automatic,"ready":ready,
        "checked":settings.checked, "failed":failed}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_tags_include_published_prereleases_but_ignore_drafts() {
        let releases: Vec<Release> = serde_json::from_str(
            r#"[
            {"tag_name":"v3.0.0","draft":true},
            {"tag_name":"v0.1.9","draft":false},
            {"tag_name":"v0.1.11","draft":false,"prerelease":true},
            {"tag_name":"v0.1.10","draft":false}]"#,
        )
        .unwrap();
        assert_eq!(newest(&releases), Some("0.1.11"));
        for invalid in [
            "",
            "1.02.3",
            "1.2",
            "1.2.3.4",
            "1.2.+3",
            "2.0.0/../x",
            "2.0.0-beta",
        ] {
            assert!(version(invalid).is_none());
        }
        assert!(redirected(
            "https://release-assets.githubusercontent.com/github-production-release-asset/a"
        ));
        for invalid in [
            "http://objects.githubusercontent.com/a",
            "https://objects.githubusercontent.com.example/a",
            "https://127.0.0.1/",
            "https://a@objects.githubusercontent.com/",
        ] {
            assert!(!redirected(invalid));
        }
    }

    #[test]
    fn manual_only_is_persistent_and_invalid_downloads_cannot_install() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let saved = run(root, "setAutoUpdate", Some(false)).unwrap();
        assert_eq!(saved["automatic"], false);
        assert_eq!(run(root, "updateStatus", None).unwrap()["checked"], 0);
        assert!(run(root, "updateStatus", Some(true)).is_err());
        let package = b"fixture";
        let hash = digest(&package[..], std::io::sink()).unwrap();
        let checksums: String = PACKAGES
            .iter()
            .map(|name| format!("{hash}  {name}\n"))
            .collect();
        assert_eq!(checksum(&checksums, PACKAGE).unwrap(), hash);
        assert!(checksum(&checksums.replace(PACKAGES[0], PACKAGES[1]), PACKAGE).is_err());
        let fake = Manifest {
            version: "999.0.0".to_owned(),
            checksums,
            signature: STANDARD.encode([1u8; 384]),
        };
        save(&root.join("updates"), "ready.json", &fake).unwrap();
        fs::write(package_path(root), package).unwrap();
        assert!(verified_package(root, "999.0.0").is_err());
        assert!(run(root, "updateStatus", None).unwrap()["ready"].is_null());
        assert!(digest(&b""[..], std::io::sink()).is_err());
    }

    #[test]
    fn check_intervals_include_offline_backoff_and_clock_changes() {
        let mut settings = Settings {
            automatic: true,
            checked: 1,
            attempted: 1,
        };
        assert!(!settings.due(PERIOD));
        assert!(settings.due(PERIOD + 1));
        settings.attempted = PERIOD + 1;
        assert!(!settings.due(PERIOD + RETRY));
        assert!(settings.due(PERIOD + RETRY + 1));
        assert!(settings.due(PERIOD - 1));
        settings.automatic = false;
        assert!(!settings.due(u64::MAX));
    }

    #[test]
    #[ignore = "Checks the public GitHub API and release asset redirect without installation"]
    fn github_metadata() {
        let client = client();
        let releases: Vec<Release> =
            serde_json::from_slice(&small(&client, RELEASES, 2_097_152).unwrap()).unwrap();
        let latest = newest(&releases).unwrap();
        let bytes = small(&client, &format!("{DOWNLOAD}/v{latest}/{SUMS}"), 1024).unwrap();
        checksum(std::str::from_utf8(&bytes).unwrap(), PACKAGE).unwrap();
    }

    #[test]
    #[ignore = "Accesses GitHub and downloads the latest signed release to a temporary directory"]
    fn github_download() {
        let dir = tempfile::tempdir().unwrap();
        let result = download(dir.path(), [0, 0, 0]).unwrap().unwrap();
        let manifest: Manifest = read(&dir.path().join("ready.json")).unwrap();
        assert_eq!(result, manifest.version);
        let expected = manifest.hash(PACKAGE).unwrap();
        assert_eq!(
            digest(
                File::open(dir.path().join(PACKAGE)).unwrap(),
                std::io::sink()
            )
            .unwrap(),
            expected
        );
    }

    #[test]
    #[ignore = "Uses current release files provided in VELIN_TEST_RELEASE"]
    fn packaged_update() {
        let dir = PathBuf::from(std::env::var_os("VELIN_TEST_RELEASE").unwrap());
        let mut manifest = Manifest {
            version: VERSION.to_owned(),
            checksums: fs::read_to_string(dir.join(SUMS)).unwrap(),
            signature: STANDARD.encode(fs::read(dir.join(SIGNATURE)).unwrap()),
        };
        for name in PACKAGES {
            let actual = digest(File::open(dir.join(name)).unwrap(), std::io::sink()).unwrap();
            assert_eq!(actual, manifest.hash(name).unwrap());
        }
        manifest.version.push('0');
        assert!(manifest.hash(PACKAGE).is_err());
        manifest.version = VERSION.to_owned();
        manifest.checksums.replace_range(0..1, "X");
        assert!(manifest.hash(PACKAGE).is_err());
    }
}

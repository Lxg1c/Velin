//! Updates have their own bounded queue. HTTP and signature checks must not
//! delay a vault lock, and this thread never receives a vault request.
use crate::Message;
use serde_json::Value;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
};
use tao::event_loop::EventLoopProxy;
use velin_core::update;

const BAD_REQUEST: &str = "Некорректный запрос обновления.";
const PACKAGE_ERROR: &str = "Проверьте обновления ещё раз. Не удалось открыть проверенный пакет.";
pub const INACTIVE: &str = "Вернитесь в открытое хранилище и повторите установку.";

#[derive(Debug, PartialEq)]
enum Action {
    Check(&'static str, Option<bool>),
    Install(String),
}

fn parse(request: &Value, unlocked: bool, active: bool) -> Result<Action, &'static str> {
    let fields = request.as_object().ok_or(BAD_REQUEST)?.len();
    if request["id"].as_u64().unwrap_or(0) == 0 {
        return Err(BAD_REQUEST);
    }
    match (request["cmd"].as_str(), fields) {
        (Some("updateStatus"), 2) => Ok(Action::Check("updateStatus", None)),
        _ if !unlocked => Err(INACTIVE),
        (Some("checkUpdate"), 2) => Ok(Action::Check("checkUpdate", None)),
        (Some("setAutoUpdate"), 3) => {
            let enabled = request["enabled"].as_bool().ok_or(BAD_REQUEST)?;
            Ok(Action::Check("setAutoUpdate", Some(enabled)))
        }
        (Some("installUpdate"), 3) => {
            if !active {
                return Err(INACTIVE);
            }
            let version = request["version"].as_str().ok_or(BAD_REQUEST)?;
            if version.len() > 32
                || version.split('.').count() != 3
                || !version
                    .split('.')
                    .all(|part| part.parse::<u32>().is_ok_and(|n| n.to_string() == part))
            {
                return Err(BAD_REQUEST);
            }
            Ok(Action::Install(version.to_owned()))
        }
        _ => Err(BAD_REQUEST),
    }
}

pub enum ResultData {
    Status(Value),
    Ready(Installer),
}

struct Job {
    generation: u64,
    id: u64,
    action: Action,
}

pub struct Updater(SyncSender<Job>);

impl Updater {
    pub fn spawn(dir: PathBuf, current: Arc<AtomicU64>, proxy: EventLoopProxy<Message>) -> Self {
        let (tx, rx) = sync_channel::<Job>(3);
        std::thread::spawn(move || {
            for job in rx {
                if current.load(Ordering::Acquire) != job.generation
                    || crate::SESSION_ENDED.load(Ordering::Acquire)
                {
                    continue;
                }
                let result = match job.action {
                    Action::Check(cmd, enabled) => {
                        update::run(&dir, cmd, enabled).map(ResultData::Status)
                    }
                    Action::Install(version) => {
                        Installer::prepare(&dir, &version).map(ResultData::Ready)
                    }
                };
                let _ = proxy.send_event(Message::Update(job.generation, job.id, result));
            }
        });
        Self(tx)
    }

    pub fn submit(
        &self,
        generation: u64,
        id: u64,
        request: &Value,
        unlocked: bool,
        active: bool,
    ) -> Result<(), String> {
        let action = parse(request, unlocked, active)?;
        self.0
            .try_send(Job {
                generation,
                id,
                action,
            })
            .map_err(|_| "Проверка обновлений занята. Попробуйте позже.".into())
    }
}

pub struct Installer {
    path: PathBuf,
    _package: File,
}

impl Installer {
    fn prepare(dir: &Path, version: &str) -> Result<Self, String> {
        #[cfg(windows)]
        {
            // NSIS updates exactly one per-user installation. Never silently
            // install a second copy for a portable or development build.
            let installed = dirs::data_local_dir()
                .map(|dir| dir.join("Programs/Velin/Velin.exe"))
                .and_then(|path| path.canonicalize().ok());
            if installed.is_none()
                || std::env::current_exe().and_then(std::fs::canonicalize).ok() != installed
            {
                return Err("Для этой копии Velin запустите установщик с GitHub вручную.".into());
            }
        }
        let path = update::package_path(dir);
        let package = open_package(&path).map_err(|_| PACKAGE_ERROR)?;
        if update::verified_package(dir, version)? != path {
            return Err(PACKAGE_ERROR.into());
        }
        Ok(Self {
            path,
            _package: package,
        })
    }

    #[cfg(windows)]
    pub fn launch(self) -> Result<(), String> {
        // Keep the deny-write/delete handle alive until CreateProcess has
        // loaded the signed installer. Neither path nor arguments come from JS.
        std::process::Command::new(&self.path)
            .arg("/S")
            .arg(format!("/VELINUPDATE={}", std::process::id()))
            .spawn()
            .map(|_| ())
            .map_err(|_| "Не удалось запустить установщик. Проверьте разрешения Windows.".into())
    }

    #[cfg(target_os = "macos")]
    pub fn launch(self) -> Result<(), String> {
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSString, NSURL};
        use std::os::unix::fs::MetadataExt;
        let original = self._package.metadata().map_err(|_| PACKAGE_ERROR)?;
        let now = self.path.symlink_metadata().map_err(|_| PACKAGE_ERROR)?;
        if (original.dev(), original.ino()) != (now.dev(), now.ino()) {
            return Err(PACKAGE_ERROR.into());
        }
        let path = NSString::from_str(self.path.to_str().ok_or(PACKAGE_ERROR)?);
        if NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&path)) {
            Ok(())
        } else {
            Err("Не удалось открыть образ обновления в macOS.".into())
        }
    }
}

fn open_package(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ only
    }
    let file = options.open(path)?;
    if !path.symlink_metadata()?.is_file() || !file.metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_status_is_available_before_unlock_and_install_needs_focus() {
        let status = json!({"id": 1, "cmd": "updateStatus"});
        let check = json!({"id": 2, "cmd": "checkUpdate"});
        let toggle = json!({"id": 3, "cmd": "setAutoUpdate", "enabled": false});
        let install = json!({"id": 4, "cmd": "installUpdate", "version": "0.1.13"});
        assert!(parse(&status, false, false).is_ok());
        for request in [&check, &toggle, &install] {
            assert!(parse(request, false, true).is_err());
            assert!(parse(request, true, true).is_ok());
        }
        assert!(parse(&install, true, false).is_err());
        assert_eq!(
            parse(&toggle, true, true),
            Ok(Action::Check("setAutoUpdate", Some(false)))
        );
    }

    #[test]
    fn update_requests_reject_paths_urls_invalid_versions_and_extra_arguments() {
        for req in [
            json!({"id": 1, "cmd": "updateStatus", "url": "https://example.test/"}),
            json!({"id": 1, "cmd": "checkUpdate", "path": "velin.exe"}),
            json!({"id": 1, "cmd": "setAutoUpdate", "enabled": "true"}),
            json!({"id": 1, "cmd": "installUpdate", "path": "velin.exe"}),
            json!({"id": 1, "cmd": "installUpdate", "version": "1.2.3", "args": []}),
            json!({"id": 1, "cmd": "installUpdate", "version": "1.2.3/../other"}),
            json!({"id": 0, "cmd": "installUpdate", "version": "1.2.3"}),
        ] {
            assert!(parse(&req, true, true).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn installer_cannot_be_replaced_during_verification_or_launch() {
        use std::fs;
        let dir = tempfile::tempdir().unwrap();
        let package = dir.path().join("installer.exe");
        fs::write(&package, b"fixture").unwrap();
        let guard = open_package(&package).unwrap();
        assert_eq!(fs::read(&package).unwrap(), b"fixture");
        assert!(fs::write(&package, b"replacement").is_err());
        assert!(fs::rename(&package, dir.path().join("changed")).is_err());
        drop(guard);
        fs::write(&package, b"released").unwrap();
    }
}

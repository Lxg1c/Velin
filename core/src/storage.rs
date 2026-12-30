use crate::{
    crypto::{MAX_FILE, TOO_BIG},
    Result,
};
use fs2::FileExt;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const DISK: &str = "Не удалось сохранить файл. Проверьте права доступа и место на диске.";

pub fn acquire(dir: &Path) -> Result<File> {
    fs::create_dir_all(dir).map_err(|_| DISK)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|_| DISK)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("session.lock"))
        .map_err(|_| DISK)?;
    file.try_lock_exclusive()
        .map_err(|_| "Хранилище уже открыто в другом окне.")?;
    Ok(file)
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX_FILE as u64 + 1).read_to_end(&mut data))
        .map_err(|_| "Не удалось прочитать файл. Проверьте доступ к хранилищу.")?;
    if data.len() > MAX_FILE {
        return Err(TOO_BIG.into());
    }
    Ok(data)
}

// Same-directory atomic replace. No plaintext ever reaches a temporary file.
pub fn write(path: &Path, ciphertext: &[u8], new: bool) -> Result<()> {
    let dir = path.parent().ok_or(DISK)?;
    let mut temp = NamedTempFile::new_in(dir).map_err(|_| DISK)?;
    temp.write_all(ciphertext)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| DISK)?;
    if new {
        temp.persist_noclobber(path)
            .map_err(|_| "Файл уже существует или недоступен для записи.")?;
    } else {
        temp.persist(path).map_err(|_| DISK)?;
    }
    #[cfg(unix)]
    if let Ok(folder) = File::open(dir) {
        let _ = folder.sync_all();
    }
    Ok(())
}

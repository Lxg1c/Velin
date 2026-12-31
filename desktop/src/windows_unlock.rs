//! Windows Hello owns a per-enrolment RSA key. Only its random identifier
//! and the OAEP-wrapped vault material are stored alongside local settings.
use std::{
    fs,
    io::{Read, Write},
    mem::{size_of, transmute},
    path::Path,
    ptr::null_mut,
    sync::atomic::{AtomicIsize, Ordering},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Security::{Authorization::ConvertSidToStringSidW, Cryptography::*, *},
        System::{LibraryLoader::*, Threading::*},
        UI::WindowsAndMessaging::IsWindow,
    },
    core::{PCWSTR, s, w},
};
use zeroize::Zeroizing;

const FILE: &str = "windows-hello.v1";
const RSA_BITS: u32 = 2048;
const WRAPPED: usize = RSA_BITS as usize / 8;
const UNAVAILABLE: &str = "Быстрый вход через Windows Hello недоступен. Используйте мастер-пароль.";
const INVALID: &str = "Настройте Windows Hello заново, войдя с мастер-паролем.";
const STORAGE: &str = "Не удалось изменить настройки Windows Hello на этом компьютере.";
static OWNER: AtomicIsize = AtomicIsize::new(0);

pub fn set_owner(hwnd: isize) {
    OWNER.store(hwnd, Ordering::Release);
}

pub fn persistent() -> bool {
    true
}

pub fn available() -> bool {
    // Keep older Windows installations usable without linking webauthn.dll.
    // This capability query does not create credentials or request a gesture.
    unsafe {
        let module = LoadLibraryExW(w!("webauthn.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if module.is_null() {
            return false;
        }
        let present = GetProcAddress(
            module,
            s!("WebAuthNIsUserVerifyingPlatformAuthenticatorAvailable"),
        )
        .is_some_and(|proc| {
            let query: unsafe extern "system" fn(*mut i32) -> i32 = transmute(proc);
            let mut supported = 0;
            query(&mut supported) == 0 && supported != 0
        });
        FreeLibrary(module);
        present && provider().is_ok()
    }
}

pub fn enabled(dir: &Path) -> bool {
    // Keep the disable action available after an OS reset or a damaged file.
    dir.join(FILE).is_file()
}

fn check(status: i32) -> Result<(), String> {
    match status {
        0 => Ok(()),
        NTE_USER_CANCELLED | E_ABORT => Err("Подтверждение Windows Hello отменено.".into()),
        NTE_NO_KEY | NTE_BAD_KEYSET | NTE_NOT_FOUND => Err(INVALID.into()),
        _ => Err(UNAVAILABLE.into()),
    }
}

// Passport key names begin with the current account's SID. No key name or
// provider can be selected by the vault, the settings file or the WebView.
fn key_name(id: &[u8; 16]) -> Result<Vec<u16>, String> {
    #[repr(C)]
    struct UserBuffer {
        user: TOKEN_USER,
        sid: [u8; SECURITY_MAX_SID_SIZE as usize],
    }
    let mut buffer = UserBuffer {
        user: TOKEN_USER::default(),
        sid: [0; SECURITY_MAX_SID_SIZE as usize],
    };
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(UNAVAILABLE.into());
        }
        let mut written = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            (&raw mut buffer).cast(),
            size_of::<UserBuffer>() as u32,
            &mut written,
        );
        CloseHandle(token);
        let mut text = null_mut();
        if ok == 0 || ConvertSidToStringSidW(buffer.user.User.Sid, &mut text) == 0 {
            return Err(UNAVAILABLE.into());
        }
        let mut name = Vec::new();
        while *text.add(name.len()) != 0 {
            name.push(*text.add(name.len()));
        }
        LocalFree(text.cast());
        name.extend(format!("//Velin//Vault-{:032x}\0", u128::from_be_bytes(*id)).encode_utf16());
        Ok(name)
    }
}

struct Handle(NCRYPT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { NCryptFreeObject(self.0) };
        }
    }
}

fn provider() -> Result<Handle, String> {
    let mut handle = 0;
    check(unsafe { NCryptOpenStorageProvider(&mut handle, MS_NGC_KEY_STORAGE_PROVIDER, 0) })?;
    Ok(Handle(handle))
}

// Passport-specific cache policy. Do not silently downgrade to a key whose
// user verification can be cached or whose policy cannot be checked.
const CACHE: PCWSTR = w!("NgcCacheType");
const AUTH_MANDATORY: u32 = 1;

impl Handle {
    fn set(&self, property: PCWSTR, value: &[u8]) -> Result<(), String> {
        check(unsafe { NCryptSetProperty(self.0, property, value.as_ptr(), value.len() as u32, 0) })
    }

    fn get(&self, property: PCWSTR) -> Result<u32, String> {
        let mut bytes = [0; 4];
        let mut len = 0;
        check(unsafe {
            NCryptGetProperty(
                self.0,
                property,
                bytes.as_mut_ptr(),
                4,
                &mut len,
                NCRYPT_SILENT_FLAG,
            )
        })?;
        if len != 4 {
            return Err(UNAVAILABLE.into());
        }
        Ok(u32::from_ne_bytes(bytes))
    }

    fn owner(&self) -> Result<(), String> {
        let hwnd = OWNER.load(Ordering::Acquire);
        if unsafe { IsWindow(hwnd as HWND) } == 0 {
            return Err(UNAVAILABLE.into());
        }
        self.set(NCRYPT_WINDOW_HANDLE_PROPERTY, &hwnd.to_ne_bytes())
    }

    fn validate(&self) -> Result<(), String> {
        let usage = self.get(NCRYPT_KEY_USAGE_PROPERTY)?;
        if self.get(CACHE)? != AUTH_MANDATORY
            || usage & NCRYPT_ALLOW_DECRYPT_FLAG == 0
            || usage & NCRYPT_ALLOW_KEY_IMPORT_FLAG != 0
            || self.get(NCRYPT_LENGTH_PROPERTY)? != RSA_BITS
            || self.get(NCRYPT_EXPORT_POLICY_PROPERTY)? != 0
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(())
    }

    fn delete(mut self) -> Result<(), String> {
        check(unsafe { NCryptDeleteKey(self.0, NCRYPT_SILENT_FLAG) })?;
        self.0 = 0; // NCryptDeleteKey released the handle.
        Ok(())
    }

    fn open(&self, id: &[u8; 16], flags: NCRYPT_FLAGS) -> Result<Option<Handle>, String> {
        let name = key_name(id)?;
        let mut key = 0;
        let status = unsafe { NCryptOpenKey(self.0, &mut key, name.as_ptr(), 0, flags) };
        if matches!(status, NTE_NO_KEY | NTE_BAD_KEYSET | NTE_NOT_FOUND) {
            return Ok(None);
        }
        check(status)?;
        Ok(Some(Handle(key)))
    }

    fn create(&self, id: &[u8; 16]) -> Result<Handle, String> {
        let name = key_name(id)?;
        let mut key = 0;
        check(unsafe {
            NCryptCreatePersistedKey(self.0, &mut key, BCRYPT_RSA_ALGORITHM, name.as_ptr(), 0, 0)
        })?;
        let key = Handle(key);
        key.set(NCRYPT_LENGTH_PROPERTY, &RSA_BITS.to_ne_bytes())?;
        key.set(
            NCRYPT_KEY_USAGE_PROPERTY,
            &NCRYPT_ALLOW_DECRYPT_FLAG.to_ne_bytes(),
        )?;
        key.set(CACHE, &AUTH_MANDATORY.to_ne_bytes())?;
        key.owner()?;
        check(unsafe { NCryptFinalizeKey(key.0, 0) })?;
        Ok(key)
    }

    fn wrap(&self, material: &[u8; 32]) -> Result<[u8; WRAPPED], String> {
        self.validate()?;
        let mut out = [0; WRAPPED];
        let mut len = 0;
        let padding = BCRYPT_OAEP_PADDING_INFO {
            pszAlgId: BCRYPT_SHA256_ALGORITHM,
            ..Default::default()
        };
        check(unsafe {
            NCryptEncrypt(
                self.0,
                material.as_ptr(),
                32,
                (&raw const padding).cast(),
                out.as_mut_ptr(),
                WRAPPED as u32,
                &mut len,
                NCRYPT_PAD_OAEP_FLAG,
            )
        })?;
        if len as usize != WRAPPED {
            return Err(UNAVAILABLE.into());
        }
        Ok(out)
    }

    fn unwrap_key(&self, wrapped: &[u8; WRAPPED]) -> Result<Zeroizing<[u8; 32]>, String> {
        self.validate()?;
        self.owner()?;
        self.set(
            NCRYPT_PIN_CACHE_IS_GESTURE_REQUIRED_PROPERTY,
            &NCRYPT_PIN_CACHE_REQUIRE_GESTURE_FLAG.to_ne_bytes(),
        )?;
        let padding = BCRYPT_OAEP_PADDING_INFO {
            pszAlgId: BCRYPT_SHA256_ALGORITHM,
            ..Default::default()
        };
        let mut out = Zeroizing::new([0u8; WRAPPED]);
        let mut len = 0;
        check(unsafe {
            NCryptDecrypt(
                self.0,
                wrapped.as_ptr(),
                WRAPPED as u32,
                (&raw const padding).cast(),
                out.as_mut_ptr(),
                WRAPPED as u32,
                &mut len,
                NCRYPT_PAD_OAEP_FLAG,
            )
        })?;
        if len != 32 {
            return Err(INVALID.into());
        }
        let mut material = Zeroizing::new([0u8; 32]);
        material.copy_from_slice(&out[..32]);
        Ok(material)
    }
}

fn read(dir: &Path) -> Result<([u8; 16], [u8; WRAPPED]), String> {
    let mut id = [0; 16];
    let mut wrapped = [0; WRAPPED];
    let mut file = fs::File::open(dir.join(FILE)).map_err(|_| INVALID)?;
    if file.metadata().map_err(|_| INVALID)?.len() != (16 + WRAPPED) as u64 {
        return Err(INVALID.into());
    }
    file.read_exact(&mut id).map_err(|_| INVALID)?;
    file.read_exact(&mut wrapped).map_err(|_| INVALID)?;
    Ok((id, wrapped))
}

pub fn enable(dir: &Path, material: &[u8; 32]) -> Result<(), String> {
    if enabled(dir) {
        return Err("Сначала отключите прежний быстрый вход.".into());
    }
    let mut id = [0; 16];
    check(unsafe {
        BCryptGenRandom(
            null_mut(),
            id.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    })?;
    let provider = provider()?;
    let key = provider.create(&id)?;
    let result = (|| {
        // Verify a fresh handle and a complete authenticated round trip before
        // committing any binding. Some Passport implementations lack RSA OAEP.
        let wrapped = key.wrap(material)?;
        let reopened = provider.open(&id, 0)?.ok_or(UNAVAILABLE)?;
        if *reopened.unwrap_key(&wrapped)? != *material {
            return Err(UNAVAILABLE.into());
        }
        let path = dir.join(FILE);
        let mut file = fs::File::create_new(&path).map_err(|_| STORAGE)?;
        let saved = file
            .write_all(&id)
            .and_then(|_| file.write_all(&wrapped))
            .and_then(|_| file.sync_all());
        if saved.is_err() {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(STORAGE.into());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = key.delete();
    }
    result
}

pub fn unlock(dir: &Path) -> Result<Zeroizing<[u8; 32]>, String> {
    let (id, wrapped) = read(dir)?;
    let provider = provider()?;
    let key = provider.open(&id, 0)?.ok_or(INVALID)?;
    key.unwrap_key(&wrapped)
}

pub fn disable(dir: &Path) -> Result<(), String> {
    if !enabled(dir) {
        return Ok(());
    }
    if let Ok((id, _)) = read(dir)
        && let Some(key) = provider()?.open(&id, NCRYPT_SILENT_FLAG)?
    {
        key.delete()?;
    }
    fs::remove_file(dir.join(FILE)).map_err(|_| STORAGE.into())
}

#[test]
fn malformed_bindings_are_rejected_before_contacting_windows_hello() {
    let dir = std::env::temp_dir().join(format!("velin-hello-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    assert!(!enabled(&dir));
    let path = dir.join(FILE);
    for len in [0, 16, 16 + WRAPPED - 1, 16 + WRAPPED + 1] {
        fs::write(&path, vec![23; len]).unwrap();
        assert!(enabled(&dir));
        assert!(read(&dir).is_err());
    }
    fs::write(&path, [23; 16 + WRAPPED]).unwrap();
    assert_eq!(read(&dir).unwrap(), ([23; 16], [23; WRAPPED]));
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

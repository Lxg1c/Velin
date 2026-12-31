//! Touch ID for the native vault worker. The Data Protection Keychain needs a
//! provisioned application identifier. Without it, keep only a Secure Enclave
//! key handle and an encrypted envelope for the lifetime of this worker.
//! Never fall back to the file-based login keychain or a Mac account password.

use block2::RcBlock;
use objc2::{
    msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_foundation::NSString;
use std::{
    cell::RefCell,
    ffi::c_void,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    rc::Rc,
    sync::{OnceLock, mpsc},
    time::Duration,
};
use zeroize::Zeroizing;

const UNAVAILABLE: &str = "Touch ID недоступен. Используйте мастер-пароль.";
const FAILED: &str =
    "Не удалось подтвердить Touch ID. Попробуйте ещё раз или введите мастер-пароль.";
const MISSING: &str = "Войдите с мастер-паролем и снова включите Touch ID.";
const DEVICE_BIOMETRICS: isize = 1; // LAPolicyDeviceOwnerAuthenticationWithBiometrics
const TOUCH_ID: isize = 1;
const CURRENT_SET: usize = 1 << 3; // kSecAccessControlBiometryCurrentSet
const PRIVATE_KEY_USAGE: usize = 1 << 30;
const DECRYPT: isize = 3; // kSecKeyOperationTypeDecrypt
const NOT_FOUND: i32 = -25300; // errSecItemNotFound

type Raw = *const c_void;
type Result<T> = std::result::Result<T, String>;
type Material = Zeroizing<[u8; 32]>;

#[link(name = "LocalAuthentication", kind = "framework")]
unsafe extern "C" {
    #[link_name = "OBJC_CLASS_$_LAContext"]
    static LA_CONTEXT: AnyClass;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFBooleanTrue: Raw;
    static kCFBooleanFalse: Raw;
    static kCFAllocatorNull: Raw;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    fn CFRelease(value: Raw);
    fn CFGetTypeID(value: Raw) -> usize;
    fn CFStringCompare(left: Raw, right: Raw, options: usize) -> isize;
    fn CFStringGetTypeID() -> usize;
    fn CFDataGetTypeID() -> usize;
    fn CFDataGetLength(data: Raw) -> isize;
    fn CFDataGetBytePtr(data: Raw) -> *const u8;
    fn CFDataCreateWithBytesNoCopy(
        allocator: Raw,
        bytes: *const u8,
        len: isize,
        deallocator: Raw,
    ) -> Raw;
    fn CFDictionaryCreateMutable(allocator: Raw, capacity: isize, keys: Raw, values: Raw) -> Raw;
    fn CFDictionarySetValue(dictionary: Raw, key: Raw, value: Raw);
    fn CFDictionaryGetValue(dictionary: Raw, key: Raw) -> Raw;
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: Raw;
    static kSecClassGenericPassword: Raw;
    static kSecAttrAccessGroup: Raw;
    static kSecAttrAccount: Raw;
    static kSecAttrService: Raw;
    static kSecAttrSynchronizable: Raw;
    static kSecAttrAccessControl: Raw;
    static kSecAttrAccessibleWhenUnlockedThisDeviceOnly: Raw;
    static kSecUseDataProtectionKeychain: Raw;
    static kSecUseAuthenticationContext: Raw;
    static kSecValueData: Raw;
    static kSecReturnData: Raw;
    static kSecAttrTokenID: Raw;
    static kSecAttrTokenIDSecureEnclave: Raw;
    static kSecAttrKeyType: Raw;
    static kSecAttrKeyTypeECSECPrimeRandom: Raw;
    static kSecAttrKeySizeInBits: Raw;
    static kSecPrivateKeyAttrs: Raw;
    static kSecAttrIsPermanent: Raw;
    static kSecKeyAlgorithmECIESEncryptionStandardVariableIVX963SHA256AESGCM: Raw;

    fn SecTaskCreateFromSelf(allocator: Raw) -> Raw;
    fn SecTaskCopyValueForEntitlement(task: Raw, entitlement: Raw, error: *mut Raw) -> Raw;
    fn SecAccessControlCreateWithFlags(
        allocator: Raw,
        protection: Raw,
        flags: usize,
        error: *mut Raw,
    ) -> Raw;
    fn SecItemAdd(attributes: Raw, result: *mut Raw) -> i32;
    fn SecItemCopyMatching(query: Raw, result: *mut Raw) -> i32;
    fn SecItemDelete(query: Raw) -> i32;
    fn SecKeyCreateRandomKey(parameters: Raw, error: *mut Raw) -> Raw;
    fn SecKeyCopyPublicKey(key: Raw) -> Raw;
    fn SecKeyCopyAttributes(key: Raw) -> Raw;
    fn SecKeyIsAlgorithmSupported(key: Raw, operation: isize, algorithm: Raw) -> u8;
    fn SecKeyCreateEncryptedData(key: Raw, algorithm: Raw, data: Raw, error: *mut Raw) -> Raw;
    fn SecKeyCreateDecryptedData(key: Raw, algorithm: Raw, data: Raw, error: *mut Raw) -> Raw;
}

// Only wrap a successful Create/Copy result, never a borrowed reference.
struct Owned(Raw);
impl Owned {
    fn new(raw: Raw) -> Result<Self> {
        if raw.is_null() {
            Err(UNAVAILABLE.into())
        } else {
            Ok(Self(raw))
        }
    }

    fn material(&self) -> Result<Material> {
        // SAFETY: the retained CFData stays alive through the copy. Never put
        // its contents into an ordinary Rust allocation, String or IPC result.
        unsafe {
            if CFGetTypeID(self.0) != CFDataGetTypeID() || CFDataGetLength(self.0) != 32 {
                return Err(MISSING.into());
            }
            let mut out = Zeroizing::new([0u8; 32]);
            std::ptr::copy_nonoverlapping(CFDataGetBytePtr(self.0), out.as_mut_ptr(), out.len());
            Ok(out)
        }
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

fn object<T: objc2::Message>(value: &Retained<T>) -> Raw {
    Retained::as_ptr(value).cast()
}

// SAFETY: CFType callbacks retain both keys and values. All callers supply
// live CF objects, NSStrings or an LAContext accepted by Security.framework.
fn dictionary(entries: &[(Raw, Raw)]) -> Result<Owned> {
    unsafe {
        let dict = Owned::new(CFDictionaryCreateMutable(
            null(),
            0,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        ))?;
        for &(key, value) in entries {
            CFDictionarySetValue(dict.0, key, value);
        }
        Ok(dict)
    }
}

fn access_control(extra: usize) -> Result<Owned> {
    unsafe {
        Owned::new(SecAccessControlCreateWithFlags(
            null(),
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            CURRENT_SET | extra,
            null_mut(),
        ))
    }
}

struct Context(Retained<AnyObject>);

impl Context {
    fn new() -> Result<Self> {
        // SAFETY: LAContext is strongly linked; use a different instance for
        // every operation. No Watch, device-password or cached-unlock policy.
        unsafe {
            let context: Option<Retained<AnyObject>> = msg_send![&LA_CONTEXT, new];
            let context = context.ok_or(UNAVAILABLE)?;
            let _: () = msg_send![&*context, setLocalizedFallbackTitle: &*NSString::from_str("")];
            Ok(Self(context))
        }
    }

    fn touch_id(&self) -> bool {
        unsafe {
            let can: bool = msg_send![&*self.0, canEvaluatePolicy: DEVICE_BIOMETRICS,
                error: null_mut::<*mut AnyObject>()];
            let kind: isize = msg_send![&*self.0, biometryType];
            can && kind == TOUCH_ID
        }
    }

    fn authenticate(&self, reason: &str) -> Result<()> {
        if !self.touch_id() {
            return Err(UNAVAILABLE.into());
        }
        // LAContext replies asynchronously on a private queue. This is the
        // dedicated vault worker, never the main AppKit thread.
        let (sender, receiver) = mpsc::channel();
        let reply = RcBlock::new(move |success: Bool, _: *mut AnyObject| {
            let _ = sender.send(success.as_bool());
        });
        unsafe {
            let _: () = msg_send![&*self.0, evaluatePolicy: DEVICE_BIOMETRICS,
                localizedReason: &*NSString::from_str(reason), reply: &*reply];
        }
        match receiver.recv_timeout(Duration::from_secs(90)) {
            Ok(true) => Ok(()),
            _ => Err(FAILED.into()),
        }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _: () = msg_send![&*self.0, invalidate];
        }
    }
}

// Use the app's *private* access group explicitly, even if a future signed
// build also belongs to a shared group. Ad-hoc builds lack this entitlement.
fn read_app_group() -> Option<Owned> {
    unsafe {
        let task = Owned::new(SecTaskCreateFromSelf(null())).ok()?;
        let name = NSString::from_str("com.apple.application-identifier");
        let group = Owned::new(SecTaskCopyValueForEntitlement(
            task.0,
            object(&name),
            null_mut(),
        ))
        .ok()?;
        (CFGetTypeID(group.0) == CFStringGetTypeID()).then_some(group)
    }
}

// Signing identity cannot change while this process runs. Keep the same
// backend throughout the worker's lifetime, including on disable and error paths.
fn app_group() -> Option<Rc<Owned>> {
    thread_local! {
        static GROUP: Option<Rc<Owned>> = read_app_group().map(Rc::new);
    }
    GROUP.with(Clone::clone)
}

fn query(dir: &Path, group: &Owned, context: &Context) -> Result<Owned> {
    let account = NSString::from_str(dir.to_str().ok_or(UNAVAILABLE)?);
    let service = NSString::from_str("dev.velin.app.device-key.v1");
    unsafe {
        // For status checks and deletion this guarantees no prompt. For reads
        // and writes only the immediately preceding Touch ID approval may work.
        let _: () = msg_send![&*context.0, setInteractionNotAllowed: true];
        dictionary(&[
            (kSecUseDataProtectionKeychain, kCFBooleanTrue),
            (kSecAttrSynchronizable, kCFBooleanFalse),
            (kSecUseAuthenticationContext, object(&context.0)),
            (kSecClass, kSecClassGenericPassword),
            (kSecAttrAccessGroup, group.0),
            (kSecAttrService, object(&service)),
            (kSecAttrAccount, object(&account)),
        ])
    }
}

fn remove(query: &Owned) -> Result<()> {
    match unsafe { SecItemDelete(query.0) } {
        0 | NOT_FOUND => Ok(()),
        _ => Err("Не удалось удалить ключ Touch ID из связки ключей.".into()),
    }
}

// Ephemeral keys have no Keychain item. They never leave the Secure Enclave
// in plaintext and their biometric ACL is checked by the private operation.
struct Session {
    dir: PathBuf,
    key: Owned,
    ciphertext: Owned,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn enclave_key() -> Result<Owned> {
    let acl = access_control(PRIVATE_KEY_USAGE)?;
    let bits = NSString::from_str("256");
    unsafe {
        let private = dictionary(&[
            (kSecAttrIsPermanent, kCFBooleanFalse),
            (kSecAttrAccessControl, acl.0),
        ])?;
        let parameters = dictionary(&[
            (kSecAttrTokenID, kSecAttrTokenIDSecureEnclave),
            (kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom),
            (kSecAttrKeySizeInBits, object(&bits)),
            (kSecPrivateKeyAttrs, private.0),
        ])?;
        let key = Owned::new(SecKeyCreateRandomKey(parameters.0, null_mut()))?;
        let attributes = Owned::new(SecKeyCopyAttributes(key.0))?;
        let token = CFDictionaryGetValue(attributes.0, kSecAttrTokenID);
        if token.is_null()
            || CFGetTypeID(token) != CFStringGetTypeID()
            || CFStringCompare(token, kSecAttrTokenIDSecureEnclave, 0) != 0
            || SecKeyIsAlgorithmSupported(
                key.0,
                DECRYPT,
                kSecKeyAlgorithmECIESEncryptionStandardVariableIVX963SHA256AESGCM,
            ) == 0
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(key)
    }
}

fn seal(dir: &Path, material: &[u8; 32]) -> Result<Session> {
    let key = enclave_key()?;
    unsafe {
        let public = Owned::new(SecKeyCopyPublicKey(key.0))?;
        // This no-copy wrapper is released before the borrowed input expires.
        let data = Owned::new(CFDataCreateWithBytesNoCopy(
            null(),
            material.as_ptr(),
            32,
            kCFAllocatorNull,
        ))?;
        let ciphertext = Owned::new(SecKeyCreateEncryptedData(
            public.0,
            kSecKeyAlgorithmECIESEncryptionStandardVariableIVX963SHA256AESGCM,
            data.0,
            null_mut(),
        ))?;
        Ok(Session {
            dir: dir.to_owned(),
            key,
            ciphertext,
        })
    }
}

pub fn persistent() -> bool {
    autoreleasepool(|_| app_group().is_some())
}

pub fn available() -> bool {
    autoreleasepool(|_| {
        let Ok(context) = Context::new() else {
            return false;
        };
        if !context.touch_id() {
            return false;
        }
        if let Some(group) = app_group() {
            // Validate effective permissions, not just the signed declaration.
            let Ok(probe) = query(Path::new("capability-probe"), &group, &context) else {
                return false;
            };
            return matches!(
                unsafe { SecItemCopyMatching(probe.0, null_mut()) },
                0 | NOT_FOUND
            );
        }
        static SUPPORTED: OnceLock<bool> = OnceLock::new();
        *SUPPORTED.get_or_init(|| enclave_key().is_ok())
    })
}

pub fn enabled(dir: &Path) -> bool {
    autoreleasepool(|_| {
        if let Some(group) = app_group() {
            let Ok(context) = Context::new() else {
                return false;
            };
            let Ok(item) = query(dir, &group, &context) else {
                return false;
            };
            // No kSecReturnData: check existence only.
            return unsafe { SecItemCopyMatching(item.0, null_mut()) == 0 };
        }
        SESSION.with_borrow(|slot| slot.as_ref().is_some_and(|session| session.dir == dir))
    })
}

pub fn enable(dir: &Path, material: &[u8; 32]) -> Result<()> {
    autoreleasepool(|_| {
        let context = Context::new()?;
        context.authenticate("включить быстрый вход в хранилище")?;
        if let Some(group) = app_group() {
            let acl = access_control(0)?;
            unsafe {
                let data = Owned::new(CFDataCreateWithBytesNoCopy(
                    null(),
                    material.as_ptr(),
                    32,
                    kCFAllocatorNull,
                ))?;
                let item = query(dir, &group, &context)?;
                // Replace a stale item only after a successful biometric check.
                remove(&item)?;
                CFDictionarySetValue(item.0, kSecAttrAccessControl, acl.0);
                CFDictionarySetValue(item.0, kSecValueData, data.0);
                if SecItemAdd(item.0, null_mut()) != 0 {
                    return Err(UNAVAILABLE.into());
                }
            }
        } else {
            let fresh = seal(dir, material)?;
            SESSION.set(Some(fresh));
        }
        Ok(())
    })
}

pub fn unlock(dir: &Path) -> Result<Material> {
    autoreleasepool(|_| {
        if let Some(group) = app_group() {
            let context = Context::new()?;
            context.authenticate("открыть хранилище")?;
            let item = query(dir, &group, &context)?;
            let mut result = null();
            unsafe {
                CFDictionarySetValue(item.0, kSecReturnData, kCFBooleanTrue);
                match SecItemCopyMatching(item.0, &mut result) {
                    0 => return Owned::new(result)?.material(),
                    NOT_FOUND => return Err(MISSING.into()),
                    _ => return Err(FAILED.into()),
                }
            }
        }
        SESSION.with_borrow_mut(|slot| {
            let current = slot.as_ref().filter(|s| s.dir == dir).ok_or(MISSING)?;
            // No reusable LAContext is supplied. Security creates one for this
            // operation only. Retire the handle after a successful decryption.
            let data = unsafe {
                SecKeyCreateDecryptedData(
                    current.key.0,
                    kSecKeyAlgorithmECIESEncryptionStandardVariableIVX963SHA256AESGCM,
                    current.ciphertext.0,
                    null_mut(),
                )
            };
            let key = Owned::new(data).map_err(|_| FAILED)?.material()?;
            *slot = seal(dir, &key).ok();
            Ok(key)
        })
    })
}

pub fn disable(dir: &Path) -> Result<()> {
    autoreleasepool(|_| {
        if let Some(group) = app_group() {
            let context = Context::new()?;
            return remove(&query(dir, &group, &context)?);
        }
        SESSION.with_borrow_mut(|slot| {
            if slot.as_ref().is_some_and(|session| session.dir == dir) {
                *slot = None;
            }
        });
        Ok(())
    })
}

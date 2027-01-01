//! Cross-platform OS authentication (Windows Hello / macOS Touch ID) and OS secret storage
//! (Windows Credential Manager / macOS Keychain / Linux Secret Service via pure-Rust `zbus`).
//!
//! Callers never branch on `cfg(target_os)`: unsupported backends report `false`/`None`/`Err`
//! so the UI falls back cleanly to PIN / Picture Click / Pattern / Arrows / Rhythm / Password.

use zeroize::Zeroizing;

/// Human-readable label for the platform biometric verifier, if this OS supports one.
pub fn biometric_label() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    {
        Some("Windows Hello")
    }
    #[cfg(target_os = "macos")]
    {
        Some("Touch ID")
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

/// True when the current device can actually perform biometric / OS user-consent verification.
pub fn biometric_available() -> bool {
    imp::biometric_available()
}

/// Runs the native OS verification prompt (blocking — call from a background thread).
pub fn verify_biometric(reason: &str) -> Result<(), String> {
    imp::verify_biometric(reason)
}

/// Stores a small secret string (e.g. cached default block passphrase, picture-click coordinates,
/// or rhythm ratios) inside the OS keychain / credential manager.
pub fn secret_store_save(key: &str, value: &str) -> Result<(), String> {
    imp::secret_store_save(key, value)
}

/// Loads a secret string from the OS keychain / credential manager.
pub fn secret_store_load(key: &str) -> Option<Zeroizing<String>> {
    imp::secret_store_load(key)
}

/// Deletes a secret string from the OS keychain / credential manager.
pub fn secret_store_delete(key: &str) -> Result<(), String> {
    imp::secret_store_delete(key)
}

// ---------------------------------------------------------------------------
// Windows: Windows Hello (UserConsentVerifier) + Credential Manager
// ---------------------------------------------------------------------------
#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use zeroize::Zeroizing;

    fn target_name(key: &str) -> Vec<u16> {
        OsStr::new(&format!("Jiyue/Security/{key}"))
            .encode_wide()
            .chain(Some(0))
            .collect()
    }

    fn ensure_winrt() {
        // S_OK / S_FALSE / RPC_E_CHANGED_MODE are all safe to ignore here.
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
    }

    pub fn biometric_available() -> bool {
        ensure_winrt();
        UserConsentVerifier::CheckAvailabilityAsync()
            .and_then(|op| op.get())
            .is_ok_and(|avail| avail == UserConsentVerifierAvailability::Available)
    }

    pub fn verify_biometric(reason: &str) -> Result<(), String> {
        ensure_winrt();
        let message = HSTRING::from(reason);
        let result = UserConsentVerifier::RequestVerificationAsync(&message)
            .and_then(|op| op.get())
            .map_err(|e| format!("Windows Hello call failed: {e}"))?;
        match result {
            UserConsentVerificationResult::Verified => Ok(()),
            UserConsentVerificationResult::Canceled => Err("Verification canceled".to_string()),
            UserConsentVerificationResult::DeviceNotPresent
            | UserConsentVerificationResult::NotConfiguredForUser => {
                Err("Windows Hello is not configured on this device".to_string())
            }
            UserConsentVerificationResult::DisabledByPolicy => {
                Err("Windows Hello is disabled by system policy".to_string())
            }
            UserConsentVerificationResult::DeviceBusy => {
                Err("Biometric device is busy".to_string())
            }
            UserConsentVerificationResult::RetriesExhausted => {
                Err("Too many biometric attempts; use fallback unlock".to_string())
            }
            _ => Err("Windows Hello verification failed".to_string()),
        }
    }

    pub fn secret_store_save(key: &str, value: &str) -> Result<(), String> {
        let mut target = target_name(key);
        let mut user = OsStr::new("jiyue")
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>();
        let bytes = Zeroizing::new(value.as_bytes().to_vec());
        let cred = CREDENTIALW {
            Flags: Default::default(),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            Comment: PWSTR::null(),
            LastWritten: FILETIME::default(),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: ptr::null_mut(),
            TargetAlias: PWSTR::null(),
            UserName: PWSTR(user.as_mut_ptr()),
        };
        unsafe { CredWriteW(&cred, 0) }
            .map_err(|e| format!("Windows Credential Manager write failed: {e}"))
    }

    pub fn secret_store_load(key: &str) -> Option<Zeroizing<String>> {
        let target = target_name(key);
        let mut out_ptr: *mut CREDENTIALW = ptr::null_mut();
        unsafe {
            CredReadW(
                PCWSTR(target.as_ptr()),
                CRED_TYPE_GENERIC,
                None,
                &mut out_ptr,
            )
        }
        .ok()?;
        if out_ptr.is_null() {
            return None;
        }
        let result = unsafe {
            let cred = &*out_ptr;
            if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                None
            } else {
                let slice = std::slice::from_raw_parts(
                    cred.CredentialBlob,
                    cred.CredentialBlobSize as usize,
                );
                String::from_utf8(slice.to_vec()).ok().map(Zeroizing::new)
            }
        };
        unsafe {
            CredFree(out_ptr.cast());
        }
        result
    }

    pub fn secret_store_delete(key: &str) -> Result<(), String> {
        let target = target_name(key);
        match unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            // Treat "not found" as already cleared.
            Err(err) if err.code().0 == 0x8007_0490u32 as i32 => Ok(()),
            Err(err) => Err(format!("Windows Credential Manager delete failed: {err}")),
        }
    }
}

// ---------------------------------------------------------------------------
// macOS: Touch ID / LocalAuthentication + Keychain (security-framework)
// ---------------------------------------------------------------------------
#[cfg(target_os = "macos")]
mod imp {
    use std::sync::mpsc;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2_foundation::{NSError, NSString};
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    use zeroize::Zeroizing;

    const SERVICE: &str = "cool.jiyue.desktop";
    // LAPolicyDeviceOwnerAuthentication = 2 (Touch ID with system password fallback)
    const LA_POLICY_DEVICE_OWNER_AUTH: isize = 2;

    #[link(name = "LocalAuthentication", kind = "framework")]
    unsafe extern "C" {}

    fn new_context() -> Option<Retained<AnyObject>> {
        let cls = objc2::class!(LAContext);
        unsafe { msg_send![cls, new] }
    }

    pub fn biometric_available() -> bool {
        let Some(ctx) = new_context() else {
            return false;
        };
        let mut err: *mut NSError = std::ptr::null_mut();
        let can: Bool = unsafe {
            msg_send![&*ctx, canEvaluatePolicy: LA_POLICY_DEVICE_OWNER_AUTH, error: &mut err]
        };
        can.as_bool()
    }

    pub fn verify_biometric(reason: &str) -> Result<(), String> {
        let ctx = new_context().ok_or_else(|| "Failed to initialize LAContext".to_string())?;
        let mut can_err: *mut NSError = std::ptr::null_mut();
        let can: Bool = unsafe {
            msg_send![&*ctx, canEvaluatePolicy: LA_POLICY_DEVICE_OWNER_AUTH, error: &mut can_err]
        };
        if !can.as_bool() {
            return Err("Touch ID / device authentication unavailable".to_string());
        }
        let ns_reason = NSString::from_str(reason);
        let (tx, rx) = mpsc::sync_channel::<Result<(), String>>(1);
        let reply = RcBlock::new(move |success: Bool, _err: *mut NSError| {
            let res = if success.as_bool() {
                Ok(())
            } else {
                Err("Touch ID canceled or failed".to_string())
            };
            let _ = tx.send(res);
        });
        unsafe {
            let _: () = msg_send![
                &*ctx,
                evaluatePolicy: LA_POLICY_DEVICE_OWNER_AUTH,
                localizedReason: &*ns_reason,
                reply: &*reply
            ];
        }
        rx.recv_timeout(Duration::from_secs(120))
            .map_err(|_| "Touch ID timed out".to_string())?
    }

    pub fn secret_store_save(key: &str, value: &str) -> Result<(), String> {
        set_generic_password(SERVICE, key, value.as_bytes())
            .map_err(|e| format!("macOS Keychain write failed: {e}"))
    }

    pub fn secret_store_load(key: &str) -> Option<Zeroizing<String>> {
        let raw = get_generic_password(SERVICE, key).ok()?;
        String::from_utf8(raw).ok().map(Zeroizing::new)
    }

    pub fn secret_store_delete(key: &str) -> Result<(), String> {
        match delete_generic_password(SERVICE, key) {
            Ok(()) => Ok(()),
            // errSecItemNotFound = -25300
            Err(err) if err.code() == -25300 => Ok(()),
            Err(err) => Err(format!("macOS Keychain delete failed: {err}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Linux: Pure-Rust Secret Service via zbus (no libdbus-1-dev required)
// ---------------------------------------------------------------------------
#[cfg(target_os = "linux")]
mod imp {
    use std::collections::HashMap;

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, Value};
    use zeroize::Zeroizing;

    const SERVICE_DEST: &str = "org.freedesktop.secrets";
    const SERVICE_PATH: &str = "/org/freedesktop/secrets";
    const SERVICE_IFACE: &str = "org.freedesktop.Secret.Service";
    const COLLECTION_IFACE: &str = "org.freedesktop.Secret.Collection";
    const ITEM_IFACE: &str = "org.freedesktop.Secret.Item";
    const DEFAULT_COLLECTION_PATH: &str = "/org/freedesktop/secrets/aliases/default";

    pub fn biometric_available() -> bool {
        // Linux desktops do not expose a single standard biometric prompt API.
        false
    }

    pub fn verify_biometric(_reason: &str) -> Result<(), String> {
        Err("Biometric prompt is not supported on this Linux desktop".to_string())
    }

    fn attributes(key: &str) -> HashMap<&str, &str> {
        let mut map = HashMap::new();
        map.insert("application", "jiyue");
        map.insert("key", key);
        map
    }

    fn open_plain_session(conn: &Connection) -> Result<OwnedObjectPath, String> {
        let svc = Proxy::new(conn, SERVICE_DEST, SERVICE_PATH, SERVICE_IFACE)
            .map_err(|e| format!("Secret Service connect failed: {e}"))?;
        let (_out, session): (zbus::zvariant::OwnedValue, OwnedObjectPath) = svc
            .call("OpenSession", &("plain", Value::from("")))
            .map_err(|e| format!("Secret Service OpenSession failed: {e}"))?;
        Ok(session)
    }

    pub fn secret_store_save(key: &str, value: &str) -> Result<(), String> {
        let conn = Connection::session().map_err(|e| format!("D-Bus session failed: {e}"))?;
        let session = open_plain_session(&conn)?;
        let col = Proxy::new(
            &conn,
            SERVICE_DEST,
            DEFAULT_COLLECTION_PATH,
            COLLECTION_IFACE,
        )
        .map_err(|e| format!("Secret Service collection failed: {e}"))?;

        let attrs = attributes(key);
        let mut props: HashMap<&str, Value<'_>> = HashMap::new();
        props.insert(
            "org.freedesktop.Secret.Item.Label",
            Value::from(format!("Jiyue Security ({key})")),
        );
        props.insert("org.freedesktop.Secret.Item.Attributes", Value::from(attrs));
        let secret: (OwnedObjectPath, Vec<u8>, Vec<u8>, &str) = (
            session,
            Vec::new(),
            value.as_bytes().to_vec(),
            "text/plain; charset=utf8",
        );
        let (_item, _prompt): (OwnedObjectPath, OwnedObjectPath) = col
            .call("CreateItem", &(props, secret, true))
            .map_err(|e| format!("Secret Service CreateItem failed: {e}"))?;
        Ok(())
    }

    pub fn secret_store_load(key: &str) -> Option<Zeroizing<String>> {
        let conn = Connection::session().ok()?;
        let session = open_plain_session(&conn).ok()?;
        let svc = Proxy::new(&conn, SERVICE_DEST, SERVICE_PATH, SERVICE_IFACE).ok()?;
        let (unlocked, _locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            svc.call("SearchItems", &(attributes(key),)).ok()?;
        let item_path = unlocked.into_iter().next()?;
        let item = Proxy::new(&conn, SERVICE_DEST, item_path, ITEM_IFACE).ok()?;
        let (_sess, _params, secret, _ct): (OwnedObjectPath, Vec<u8>, Vec<u8>, String) =
            item.call("GetSecret", &(session,)).ok()?;
        String::from_utf8(secret).ok().map(Zeroizing::new)
    }

    pub fn secret_store_delete(key: &str) -> Result<(), String> {
        let conn = Connection::session().map_err(|e| format!("D-Bus session failed: {e}"))?;
        let svc = Proxy::new(&conn, SERVICE_DEST, SERVICE_PATH, SERVICE_IFACE)
            .map_err(|e| format!("Secret Service connect failed: {e}"))?;
        let (unlocked, _locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = svc
            .call("SearchItems", &(attributes(key),))
            .map_err(|e| format!("Secret Service SearchItems failed: {e}"))?;
        for path in unlocked {
            let item = Proxy::new(&conn, SERVICE_DEST, path, ITEM_IFACE)
                .map_err(|e| format!("Secret Service item open failed: {e}"))?;
            let _prompt: OwnedObjectPath = item
                .call("Delete", &())
                .map_err(|e| format!("Secret Service delete failed: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod imp {
    use zeroize::Zeroizing;

    pub fn biometric_available() -> bool {
        false
    }
    pub fn verify_biometric(_reason: &str) -> Result<(), String> {
        Err("Biometric authentication unsupported on this platform".to_string())
    }
    pub fn secret_store_save(_key: &str, _value: &str) -> Result<(), String> {
        Err("OS secret store unsupported on this platform".to_string())
    }
    pub fn secret_store_load(_key: &str) -> Option<Zeroizing<String>> {
        None
    }
    pub fn secret_store_delete(_key: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biometric_availability_check_never_panics() {
        let _label = biometric_label();
        let _avail = biometric_available();
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_credential_manager_roundtrip() {
        let key = format!("jiyue_selftest_{}", std::process::id());
        let secret = "jiyue-roundtrip-secret-中文-123";
        let _ = secret_store_delete(&key);
        assert!(secret_store_load(&key).is_none());
        secret_store_save(&key, secret).expect("save to Windows Credential Manager");
        let loaded = secret_store_load(&key).expect("load back from Windows Credential Manager");
        assert_eq!(loaded.as_str(), secret);
        secret_store_delete(&key).expect("delete test credential");
        assert!(secret_store_load(&key).is_none());
    }
}

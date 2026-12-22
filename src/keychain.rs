use std::sync::Once;

use keyring_core::Entry;

use crate::error::AppError;

const SERVICE_NAME: &str = "com.yayanbachtiar.db-client";

static INIT: Once = Once::new();

/// Initializes the platform-native credential store once per process.
pub fn init_store() {
    INIT.call_once(|| {
        #[cfg(target_os = "macos")]
        {
            if let Ok(store) = apple_native_keyring_store::keychain::Store::new() {
                keyring_core::set_default_store(store);
            }
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(store) = zbus_secret_service_keyring_store::Store::new() {
                keyring_core::set_default_store(store);
            }
        }
        #[cfg(windows)]
        {
            if let Ok(store) = windows_native_keyring_store::Store::new() {
                keyring_core::set_default_store(store);
            }
        }
    });
}

fn entry_for(connection_id: &str) -> Result<Entry, AppError> {
    init_store();
    Entry::new(SERVICE_NAME, connection_id).map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn save_password(connection_id: &str, password: &str) -> Result<(), AppError> {
    let entry = entry_for(connection_id)?;
    entry
        .set_password(password)
        .map_err(|e| AppError::Keychain(e.to_string()))
}

pub fn get_password(connection_id: &str) -> Result<Option<String>, AppError> {
    let entry = entry_for(connection_id)?;
    match entry.get_password() {
        Ok(pw) => Ok(Some(pw)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::Keychain(e.to_string())),
    }
}

pub fn delete_password(connection_id: &str) -> Result<(), AppError> {
    let entry = entry_for(connection_id)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Keychain(e.to_string())),
    }
}

//! Where the access tokens are kept.
//!
//! By default in `credentials.toml` in the user's profile, which Windows closes to other
//! users. The Credential Manager can be chosen instead. Passwords are never stored.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use secrecy::{ExposeSecret, SecretString};
use thiserror::Error;

use crate::config::SecretBackend;
use crate::{Paths, atomic_write};

#[derive(Debug, Error)]
pub enum SecretError {
    #[error("could not access credentials file: {0}")]
    Io(#[from] std::io::Error),
    #[error("credentials file is malformed: {0}")]
    Malformed(String),
    #[error("Credential Manager error: {0}")]
    Keyring(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKey {
    JellyfinToken,
    AniListToken,
    KuraApiKey,
}

impl SecretKey {
    fn name(self) -> &'static str {
        match self {
            Self::JellyfinToken => "jellyfin_token",
            Self::AniListToken => "anilist_token",
            Self::KuraApiKey => "kura_api_key",
        }
    }
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: SecretKey) -> Result<Option<SecretString>, SecretError>;
    fn set(&self, key: SecretKey, value: &SecretString) -> Result<(), SecretError>;
    fn delete(&self, key: SecretKey) -> Result<(), SecretError>;
}

pub fn open_secret_store(
    backend: SecretBackend,
    paths: &Paths,
) -> Result<Box<dyn SecretStore>, SecretError> {
    Ok(match backend {
        SecretBackend::File => Box::new(FileSecretStore::new(paths.credentials_file())),
        SecretBackend::CredentialManager => Box::new(KeyringSecretStore::new()?),
    })
}

/// A TOML file in the user's profile.
pub struct FileSecretStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileSecretStore {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read(path: &Path) -> Result<BTreeMap<String, String>, SecretError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(e) => return Err(e.into()),
        };
        toml::from_str(&text).map_err(|e| SecretError::Malformed(e.message().to_owned()))
    }

    fn write(&self, values: &BTreeMap<String, String>) -> Result<(), SecretError> {
        let text = toml::to_string(values).map_err(|e| SecretError::Malformed(e.to_string()))?;
        atomic_write(&self.path, text.as_bytes())?;
        Ok(())
    }
}

impl SecretStore for FileSecretStore {
    fn get(&self, key: SecretKey) -> Result<Option<SecretString>, SecretError> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        Ok(Self::read(&self.path)?
            .remove(key.name())
            .map(SecretString::from))
    }

    fn set(&self, key: SecretKey, value: &SecretString) -> Result<(), SecretError> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut values = Self::read(&self.path)?;
        values.insert(key.name().to_owned(), value.expose_secret().to_owned());
        self.write(&values)
    }

    fn delete(&self, key: SecretKey) -> Result<(), SecretError> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut values = Self::read(&self.path)?;
        if values.remove(key.name()).is_some() {
            self.write(&values)?;
        }
        Ok(())
    }
}

const KEYRING_SERVICE: &str = "musubi";

/// The Windows Credential Manager. It takes at most 2560 bytes per entry.
pub struct KeyringSecretStore;

fn keyring_err(e: keyring_core::Error) -> SecretError {
    SecretError::Keyring(e.to_string())
}

impl KeyringSecretStore {
    pub fn new() -> Result<Self, SecretError> {
        let store = windows_native_keyring_store::Store::new().map_err(keyring_err)?;
        keyring_core::set_default_store(store);
        Ok(Self)
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: SecretKey) -> Result<Option<SecretString>, SecretError> {
        let entry = keyring_core::Entry::new(KEYRING_SERVICE, key.name()).map_err(keyring_err)?;
        match entry.get_password() {
            Ok(value) => Ok(Some(SecretString::from(value))),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(keyring_err(e)),
        }
    }

    fn set(&self, key: SecretKey, value: &SecretString) -> Result<(), SecretError> {
        keyring_core::Entry::new(KEYRING_SERVICE, key.name())
            .and_then(|entry| entry.set_password(value.expose_secret()))
            .map_err(keyring_err)
    }

    fn delete(&self, key: SecretKey) -> Result<(), SecretError> {
        let entry = keyring_core::Entry::new(KEYRING_SERVICE, key.name()).map_err(keyring_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(keyring_err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_store_keeps_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.toml");
        let store = FileSecretStore::new(path);

        assert!(store.get(SecretKey::AniListToken).unwrap().is_none());
        store
            .set(SecretKey::AniListToken, &SecretString::from("abc"))
            .unwrap();
        store
            .set(SecretKey::JellyfinToken, &SecretString::from("def"))
            .unwrap();

        let value = store.get(SecretKey::AniListToken).unwrap().unwrap();
        assert_eq!(value.expose_secret(), "abc");

        store.delete(SecretKey::AniListToken).unwrap();
        assert!(store.get(SecretKey::AniListToken).unwrap().is_none());
        assert!(store.get(SecretKey::JellyfinToken).unwrap().is_some());
    }

    /// Tokens of AniList have about a thousand characters.
    #[test]
    fn the_credential_manager_takes_an_anilist_token() {
        KeyringSecretStore::new().unwrap();
        let entry = keyring_core::Entry::new("musubi-test", "anilist_token").unwrap();
        let token = "x".repeat(1200);
        entry.set_password(&token).unwrap();
        assert_eq!(entry.get_password().unwrap(), token);
        entry.delete_credential().unwrap();
    }
}

//! API keys per provider. Windows: Credential Manager. Elsewhere (development
//! only): kept in memory for the life of the process.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::{AppError, AppResult};

pub trait KeyStore: Send + Sync {
    fn get(&self, provider: &str) -> Option<String>;
    fn set(&self, provider: &str, key: &str) -> AppResult<()>;
    fn delete(&self, provider: &str) -> AppResult<()>;
}

#[derive(Default)]
pub struct Memory(Mutex<HashMap<String, String>>);

impl KeyStore for Memory {
    fn get(&self, provider: &str) -> Option<String> {
        self.0.lock().ok()?.get(provider).cloned()
    }
    fn set(&self, provider: &str, key: &str) -> AppResult<()> {
        self.0
            .lock()
            .map_err(|_| AppError::Internal("Coffre de clés indisponible".into()))?
            .insert(provider.to_string(), key.to_string());
        Ok(())
    }
    fn delete(&self, provider: &str) -> AppResult<()> {
        self.0
            .lock()
            .map_err(|_| AppError::Internal("Coffre de clés indisponible".into()))?
            .remove(provider);
        Ok(())
    }
}

#[cfg(windows)]
pub struct System(&'static str);

#[cfg(windows)]
impl System {
    fn entry(&self, provider: &str) -> AppResult<keyring::Entry> {
        keyring::Entry::new("Worket", &format!("{}:{provider}", self.0))
            .map_err(|e| AppError::Internal(format!("Coffre de clés Windows indisponible : {e}")))
    }
}

#[cfg(windows)]
impl KeyStore for System {
    fn get(&self, provider: &str) -> Option<String> {
        self.entry(provider).ok()?.get_password().ok()
    }
    fn set(&self, provider: &str, key: &str) -> AppResult<()> {
        self.entry(provider)?
            .set_password(key)
            .map_err(|e| AppError::Internal(format!("Impossible d'enregistrer la clé : {e}")))
    }
    fn delete(&self, provider: &str) -> AppResult<()> {
        match self.entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Internal(format!(
                "Impossible de supprimer la clé : {e}"
            ))),
        }
    }
}

/// The key store used by the running app for AI providers.
pub fn system() -> Box<dyn KeyStore> {
    system_in("ai")
}

/// A key store whose entries are named `<namespace>:<name>` in the OS vault.
pub fn system_in(namespace: &'static str) -> Box<dyn KeyStore> {
    #[cfg(windows)]
    {
        Box::new(System(namespace))
    }
    #[cfg(not(windows))]
    {
        let _ = namespace;
        Box::new(Memory::default())
    }
}

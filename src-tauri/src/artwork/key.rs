//! The user's own key for SteamGridDB.
//!
//! It is kept in the key store of the system and nowhere else: not in the
//! database, not in the log and never in anything sent to the interface.

use std::sync::{Mutex, PoisonError};

use keyring::{Entry, Error};
use serde::Serialize;

use super::steamgriddb::apart;
use crate::{
    brand,
    errors::{AppError, AppResult, Cause, ErrorCode},
};

const USER: &str = "SteamGridDB";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub present: bool,
    /// This system has no key store, so the key is forgotten when the app closes.
    pub only_this_session: bool,
}

/// `None` until the key store was asked for the first time.
#[derive(Default)]
pub struct KeyStore(Mutex<Option<Held>>);

#[derive(Clone, Default)]
struct Held {
    key: Option<String>,
    only_this_session: bool,
}

impl KeyStore {
    fn held(&self) -> Held {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        slot.get_or_insert_with(|| {
            let key = apart(|| entry()?.get_password())
                .inspect_err(|error| {
                    if !matches!(error, Error::NoEntry) {
                        log::warn!("The key store could not be read: {}", describe(error));
                    }
                })
                .ok();
            Held {
                key,
                only_this_session: false,
            }
        })
        .clone()
    }

    pub fn status(&self) -> KeyStatus {
        let held = self.held();
        KeyStatus {
            present: held.key.is_some(),
            only_this_session: held.only_this_session,
        }
    }

    pub fn get(&self) -> Option<String> {
        self.held().key
    }

    /// Without a key store the key is only kept until the app closes. Writing it to
    /// a normal file would not be safe.
    pub fn set(&self, key: &str) -> KeyStatus {
        let stored = apart(|| entry()?.set_password(key));
        if let Err(error) = &stored {
            log::warn!("The key could not be stored: {}", describe(error));
        }
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held {
            key: Some(key.to_owned()),
            only_this_session: stored.is_err(),
        });
        self.status()
    }

    pub fn delete(&self) -> AppResult<KeyStatus> {
        let held = self.held();
        match apart(|| entry()?.delete_credential()) {
            Ok(()) | Err(Error::NoEntry) => {}
            Err(_) if held.only_this_session => {}
            Err(error) => {
                return Err(
                    AppError::new(ErrorCode::KeyDelete, Cause::Unknown).details(describe(&error))
                );
            }
        }
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held::default());
        Ok(self.status())
    }
}

fn entry() -> keyring::Result<Entry> {
    // Tests must never touch the key of a real installation.
    let testing = cfg!(debug_assertions) && std::env::var_os("DUMBOOJOO_DATA_DIR").is_some();
    let service = if testing {
        format!("{} (Test)", brand::APP_NAME)
    } else {
        brand::APP_NAME.to_owned()
    };
    Entry::new(&service, USER)
}

/// Some errors carry the stored bytes, so only their kind is written down.
fn describe(error: &Error) -> String {
    match error {
        Error::PlatformFailure(cause) | Error::NoStorageAccess(cause) => cause.to_string(),
        Error::NoEntry => "no entry".into(),
        Error::NoDefaultStore => "no key store".into(),
        _ => "unexpected answer".into(),
    }
}

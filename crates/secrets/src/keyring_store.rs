use keyring::{Entry, Error};
use zeroize::Zeroize;

use crate::{Deleted, Operation, SERVICE, Secret, SecretError, SecretName, SecretStore, detail};

#[derive(Debug)]
pub struct KeyringStore {
    service: &'static str,
}

impl KeyringStore {
    pub fn open() -> Result<KeyringStore, SecretError> {
        KeyringStore::open_service(SERVICE)
    }

    pub(crate) fn open_service(service: &'static str) -> Result<KeyringStore, SecretError> {
        store_ready()?;
        Ok(KeyringStore { service })
    }

    fn entry(&self, name: &SecretName, operation: Operation) -> Result<Entry, SecretError> {
        Entry::new(self.service, name.as_str()).map_err(|e| map_error(e, operation, name, None))
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, name: &SecretName) -> Result<Secret, SecretError> {
        let value = self.entry(name, Operation::Get)?.get_password().map_err(|e| map_error(e, Operation::Get, name, None))?;
        Secret::new(value)
    }

    fn set(&self, name: &SecretName, secret: &Secret) -> Result<(), SecretError> {
        let entry = self.entry(name, Operation::Set)?;
        entry.set_password(secret.expose()).map_err(|e| map_error(e, Operation::Set, name, Some(secret.expose())))
    }

    fn delete(&self, name: &SecretName) -> Result<Deleted, SecretError> {
        match self.entry(name, Operation::Delete)?.delete_credential() {
            Ok(()) => Ok(Deleted::Removed),
            Err(Error::NoEntry) => Ok(Deleted::WasAbsent),
            Err(e) => Err(map_error(e, Operation::Delete, name, None)),
        }
    }
}

fn store_ready() -> Result<(), SecretError> {
    match Entry::store_status() {
        Ok(()) => Ok(()),
        Err(e) => Err(no_store(e)),
    }
}

pub(crate) fn no_store(error: &Error) -> SecretError {
    let reason = match error {
        Error::PlatformFailure(_)
        | Error::NoStorageAccess(_)
        | Error::NoDefaultStore
        | Error::Invalid(..)
        | Error::NotSupportedByStore(_)
        | Error::BadStoreFormat(_) => detail(error.to_string(), None),
        Error::BadEncoding(_) | Error::BadDataFormat(..) => "the store answered with malformed data".to_owned(),
        _ => "the store could not be opened, for a reason this version of Archforge does not recognise".to_owned(),
    };
    SecretError::NoSecureStore { reason }
}

pub(crate) fn map_error(error: Error, operation: Operation, name: &SecretName, secret: Option<&str>) -> SecretError {
    let name_text = name.as_str().to_owned();
    let platform = |detail: String| SecretError::Platform { operation, name: name.as_str().to_owned(), detail };
    match error {
        Error::NoEntry => SecretError::NotFound { name: name_text },
        Error::NoDefaultStore => match Entry::store_status() {
            Err(e) => no_store(e),
            Ok(()) => SecretError::NoSecureStore { reason: "no credential store is set".to_owned() },
        },
        Error::NoStorageAccess(e) => SecretError::Denied { name: name_text, detail: detail(e.to_string(), secret) },
        Error::PlatformFailure(e) => platform(detail(e.to_string(), secret)),
        Error::BadEncoding(mut bytes) => {
            bytes.zeroize();
            SecretError::NotText { name: name_text }
        }
        Error::BadDataFormat(mut bytes, _) => {
            bytes.zeroize();
            platform("the stored value is malformed".to_owned())
        }
        Error::BadStoreFormat(reason) => platform(detail(format!("the store is malformed: {reason}"), secret)),
        Error::TooLong(attribute, limit) => platform(detail(format!("'{attribute}' is longer than the store's limit of {limit}"), secret)),
        Error::Invalid(attribute, reason) => platform(detail(format!("'{attribute}' is invalid: {reason}"), secret)),
        Error::Ambiguous(entries) => platform(format!("{} entries match the name", entries.len())),
        Error::NotSupportedByStore(issue) => platform(detail(format!("the store does not support it: {issue}"), secret)),
        _ => platform("the store failed in a way this version of Archforge does not recognise".to_owned()),
    }
}

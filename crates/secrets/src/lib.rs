use std::borrow::Cow;
use std::fmt;

use zeroize::Zeroize;

mod keyring_store;
#[cfg(any(test, feature = "testing"))]
mod memory;

pub use keyring_store::KeyringStore;
#[cfg(any(test, feature = "testing"))]
pub use memory::MemoryStore;

pub const SERVICE: &str = "Archforge";

pub const MAX_SECRET_BYTES: usize = 1024;

pub const MAX_NAME_BYTES: usize = 64;

pub const MAX_DETAIL_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SecretName(Cow<'static, str>);

impl SecretName {
    pub const ANTHROPIC_API_KEY: SecretName = SecretName(Cow::Borrowed("anthropic-api-key"));
    pub const OPENAI_API_KEY: SecretName = SecretName(Cow::Borrowed("openai-api-key"));

    pub fn new(name: &str) -> Result<SecretName, SecretError> {
        match name_problem(name) {
            None => Ok(SecretName(Cow::Owned(name.to_owned()))),
            Some(reason) => Err(SecretError::InvalidName { bytes: name.len(), reason }),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SecretName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("it is empty".to_owned());
    }
    if name.len() > MAX_NAME_BYTES {
        return Some(format!("it is longer than {MAX_NAME_BYTES} bytes"));
    }
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Some("it does not start with a lowercase letter".to_owned());
    }
    name.char_indices()
        .find(|(_, c)| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-'))
        .map(|(at, _)| format!("the character at byte {at} is not a lowercase letter, a digit or a hyphen"))
}

/// ```compile_fail
/// let secret = archforge_secrets::Secret::new("sk-example".to_owned()).unwrap();
/// println!("{secret}");
/// ```
/// ```compile_fail
/// let secret = archforge_secrets::Secret::new("sk-example".to_owned()).unwrap();
/// let copy = secret.clone();
/// ```
pub struct Secret(String);

pub const REDACTED: &str = "Secret(<redacted>)";

impl Secret {
    pub fn new(mut value: String) -> Result<Secret, SecretError> {
        if value.is_empty() {
            return Err(SecretError::EmptySecret);
        }
        if value.len() > MAX_SECRET_BYTES {
            let bytes = value.len();
            value.zeroize();
            return Err(SecretError::SecretTooLong { bytes, max: MAX_SECRET_BYTES });
        }
        Ok(Secret(value))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn duplicate(&self) -> Secret {
        Secret(self.0.clone())
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deleted {
    Removed,
    WasAbsent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Get,
    Set,
    Delete,
}

impl fmt::Display for Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Operation::Get => "read",
            Operation::Set => "save",
            Operation::Delete => "remove",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    NoSecureStore { reason: String },
    NotFound { name: String },
    Denied { name: String, detail: String },
    InvalidName { bytes: usize, reason: String },
    EmptySecret,
    SecretTooLong { bytes: usize, max: usize },
    NotText { name: String },
    Platform { operation: Operation, name: String, detail: String },
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretError::NoSecureStore { reason } => {
                write!(
                    f,
                    "this system has no secure credential store, so API keys cannot be saved ({reason}); set one up, such as a Secret Service on Linux, and restart Archforge"
                )
            }
            SecretError::NotFound { name } => write!(f, "no secret named '{name}' is in the credential store"),
            SecretError::Denied { name, detail } => {
                write!(f, "the credential store refused access to '{name}' (it is locked, or the request was declined): {detail}")
            }
            SecretError::InvalidName { bytes, reason } => write!(
                f,
                "a secret name of {bytes} bytes was refused because {reason}; a name is 1 to {MAX_NAME_BYTES} lowercase letters, digits and hyphens, starting with a letter"
            ),
            SecretError::EmptySecret => f.write_str("a secret cannot be empty"),
            SecretError::SecretTooLong { bytes, max } => write!(f, "a secret of {bytes} bytes is longer than the {max} bytes allowed"),
            SecretError::NotText { name } => write!(f, "the secret named '{name}' is not UTF-8 text"),
            SecretError::Platform { operation, name, detail } => {
                write!(f, "the credential store could not {operation} '{name}': {detail}")
            }
        }
    }
}

impl std::error::Error for SecretError {}

pub(crate) fn detail(mut text: String, secret: Option<&str>) -> String {
    if let Some(secret) = secret.filter(|s| !s.is_empty() && text.contains(*s)) {
        let scrubbed = text.replace(secret, "<redacted>");
        text.zeroize();
        text = scrubbed;
    }
    capped(text)
}

fn capped(mut text: String) -> String {
    if text.len() > MAX_DETAIL_BYTES {
        let mut end = MAX_DETAIL_BYTES;
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.truncate(end);
        text.push('…');
    }
    text
}

pub fn held_names() -> [SecretName; 2] {
    [SecretName::ANTHROPIC_API_KEY, SecretName::OPENAI_API_KEY]
}

pub fn held_key_in(store: &dyn SecretStore, text: &str) -> Result<Option<SecretName>, SecretError> {
    for name in held_names() {
        match store.get(&name) {
            Ok(secret) if text.contains(secret.expose()) => return Ok(Some(name)),
            Ok(_) | Err(SecretError::NotFound { .. } | SecretError::NoSecureStore { .. }) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &SecretName) -> Result<Secret, SecretError>;
    fn set(&self, name: &SecretName, secret: &Secret) -> Result<(), SecretError>;
    fn delete(&self, name: &SecretName) -> Result<Deleted, SecretError>;
}

#[cfg(test)]
mod tests;

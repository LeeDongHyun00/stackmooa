use secrecy::zeroize::Zeroize;

use crate::contracts::common::Message;
use crate::contracts::ipc::{AppError, ErrorCode};
use crate::errors;

/// Never carries a secret: the texts come from us or from the operating system.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SecretError {
    /// Locked, refused by the person or broken. It says nothing about the token: never delete it or call it invalid because of this.
    #[error("the secure storage can't be used: {0}")]
    Unavailable(String),
    /// The only answer that means a secret is gone.
    #[error("there is no such secret")]
    NotFound,
    /// The check was used up or its time is over.
    #[error("this check is over")]
    Expired,
    #[error("this name is not one of this app's entries")]
    NotOurs,
    #[error("{0}")]
    Internal(&'static str),
}

/// The errors of the crate can carry the stored bytes and print them with `Debug`. They end here.
impl From<keyring_core::Error> for SecretError {
    fn from(error: keyring_core::Error) -> Self {
        use keyring_core::Error;
        let why = match error {
            Error::NoEntry => return Self::NotFound,
            Error::PlatformFailure(cause) | Error::NoStorageAccess(cause) => cause.to_string(),
            Error::BadEncoding(mut bytes) | Error::BadDataFormat(mut bytes, _) => {
                bytes.zeroize();
                "the stored value can't be read".to_owned()
            }
            _ => "the request was refused".to_owned(),
        };
        Self::Unavailable(why)
    }
}

impl From<SecretError> for AppError {
    fn from(error: SecretError) -> Self {
        let (code, key, retryable) = match error {
            SecretError::Unavailable(_) => (ErrorCode::SecretStoreUnavailable, "error.secret_store_unavailable", true),
            SecretError::NotFound => (ErrorCode::NotFound, "error.not_found", false),
            SecretError::Expired => (ErrorCode::Expired, "error.expired", false),
            SecretError::NotOurs | SecretError::Internal(_) => return errors::internal(),
        };
        Self { code, message: Message::new(key), retryable, reason: None }
    }
}

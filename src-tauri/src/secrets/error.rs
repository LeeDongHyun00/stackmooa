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
    /// The thread that does all the work is gone. Only a new start of the app helps.
    #[error("the thread for the secure storage has stopped")]
    Stopped,
    #[error("the time of this check is over")]
    Expired,
    /// Someone clicked twice. Whoever saves a checked token answers this and `Saved` in its own words.
    #[error("this token is being saved right now")]
    BeingSaved,
    #[error("this token has been saved already")]
    Saved,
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
            Error::TooLong(..) => "the value is too long for it".to_owned(),
            Error::Invalid(..) => "it doesn't take this name or value".to_owned(),
            Error::Ambiguous(_) => "it has several entries with this name".to_owned(),
            Error::BadStoreFormat(_) => "its data is broken".to_owned(),
            Error::NoDefaultStore => "there is none".to_owned(),
            Error::NotSupportedByStore(_) => "it can't do this".to_owned(),
            _ => "the request was refused".to_owned(),
        };
        Self::Unavailable(why)
    }
}

impl From<SecretError> for AppError {
    fn from(error: SecretError) -> Self {
        let (code, key, retryable) = match error {
            SecretError::Unavailable(_) => (ErrorCode::SecretStoreUnavailable, "error.secret_store_unavailable", true),
            SecretError::Stopped => (ErrorCode::SecretStoreUnavailable, "error.secret_store_unavailable", false),
            SecretError::NotFound => (ErrorCode::NotFound, "error.not_found", false),
            SecretError::Expired => (ErrorCode::Expired, "error.expired", false),
            // If that save fails, the token can be saved again.
            SecretError::BeingSaved => return errors::internal(),
            // Trying again changes none of these.
            SecretError::Saved | SecretError::NotOurs | SecretError::Internal(_) => {
                return Self { retryable: false, ..errors::internal() };
            }
        };
        Self { code, message: Message::new(key), retryable, reason: None }
    }
}

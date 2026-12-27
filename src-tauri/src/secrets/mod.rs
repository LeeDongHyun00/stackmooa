//! Tokens, webhook addresses and AI keys. They live in the vault of the operating system and nowhere else
//! (docs/stage1/05-security.md, chapter 2). The database only keeps the name of an entry (`secret_ref`).
//!
//! The way of a token: [`Secret::accept`] cleans and checks what was pasted, [`Held`] keeps it while the
//! person decides, [`Vault::save`] stores it and returns its name.

mod error;
mod held;
mod name;
mod shelf;
#[cfg(test)]
pub(crate) mod tests;
mod value;
mod vault;

pub use error::SecretError;
pub use held::{Held, Taken};
pub use name::{SecretKind, random_id};
pub use value::{MAX_UNITS, Refused, Secret};
pub use vault::{Cleanup, Vault};

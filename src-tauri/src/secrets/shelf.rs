//! The store of the operating system. Which one it is, is decided only here.
//!
//! macOS: the file based login keychain, because the other one needs a signed app. With an Apple membership,
//! change `system` and the feature in `Cargo.toml`.

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use keyring_core::{CredentialStore, Entry, Error, Result};
use secrecy::zeroize::Zeroize;

use super::name::{Name, Owner};

/// What the worker needs from a store. Tests put a fake one here.
pub trait Shelf: Send {
    fn write(&self, name: &Name, value: &str) -> Result<()>;
    fn read(&self, name: &Name) -> Result<String>;
    fn remove(&self, name: &Name) -> Result<()>;
    /// The names of this owner's entries, without their values.
    fn names(&self, owner: &Owner) -> Result<Vec<Name>>;
}

/// Looks after every change whether it stayed, and does it again if not.
///
/// If two programs change different entries at the same moment, Windows reports success to both and forgets one
/// of the changes: seen in about 1 of 50 changes with four programs writing without a pause. A change
/// that is lost later than after `pause` isn't noticed.
pub struct Sure<S> {
    pub shelf: S,
    /// A change can still be lost while another program finishes its own.
    pub pause: Duration,
}

pub const PAUSE: Duration = Duration::from_millis(150);
const TRIES: usize = 5;

impl<S: Shelf> Sure<S> {
    fn until_it_stays(&self, change: impl Fn() -> Result<()>, is_done: impl Fn() -> Result<bool>) -> Result<()> {
        for _ in 0..TRIES {
            change()?;
            thread::sleep(self.pause);
            if is_done()? {
                return Ok(());
            }
        }
        Err(Error::NoStorageAccess("a change was lost every time".into()))
    }

    fn holds(&self, name: &Name, value: &str) -> Result<bool> {
        match self.shelf.read(name) {
            Ok(mut stored) => {
                let is_same = stored == value;
                stored.zeroize();
                Ok(is_same)
            }
            Err(Error::NoEntry) => Ok(false),
            Err(error) => Err(error),
        }
    }
}

impl<S: Shelf> Shelf for Sure<S> {
    fn write(&self, name: &Name, value: &str) -> Result<()> {
        let look = || {
            // It was written, but the save fails and nobody gets its name.
            self.holds(name, value).inspect_err(|_| drop(self.shelf.remove(name)))
        };
        self.until_it_stays(|| self.shelf.write(name, value), look)
    }

    fn read(&self, name: &Name) -> Result<String> {
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> Result<()> {
        let remove = || match self.shelf.remove(name) {
            Err(Error::NoEntry) => Ok(()),
            result => result,
        };
        let is_gone = || Ok(!self.shelf.names(&name.owner)?.contains(name));
        self.until_it_stays(remove, is_gone)
    }

    fn names(&self, owner: &Owner) -> Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

pub struct SystemShelf(Arc<CredentialStore>);

impl SystemShelf {
    pub fn open() -> Result<Sure<Self>> {
        Ok(Sure { shelf: Self(system()?), pause: PAUSE })
    }
}

impl Shelf for SystemShelf {
    fn write(&self, name: &Name, value: &str) -> Result<()> {
        entry(&self.0, name)?.set_password(value)
    }

    fn read(&self, name: &Name) -> Result<String> {
        entry(&self.0, name)?.get_password()
    }

    fn remove(&self, name: &Name) -> Result<()> {
        entry(&self.0, name)?.delete_credential()
    }

    fn names(&self, owner: &Owner) -> Result<Vec<Name>> {
        let mut names = Vec::new();
        for found in search(&self.0, owner)? {
            match full_name(&found) {
                Ok(text) => names.extend(Name::parse(owner, &text)),
                // Removed by someone else since the search.
                Err(Error::NoEntry) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(names)
    }
}

#[cfg(windows)]
fn system() -> Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

/// `Local` keeps the entry on this computer. The default would let it follow the person to other ones.
#[cfg(windows)]
fn entry(store: &Arc<CredentialStore>, name: &Name) -> Result<Entry> {
    store.build("", "", Some(&HashMap::from([("target", name.to_string().as_str()), ("persistence", "Local")])))
}

/// The crate compares the names of all entries with the pattern and returns only ours.
#[cfg(windows)]
fn search(store: &Arc<CredentialStore>, owner: &Owner) -> Result<Vec<Entry>> {
    let pattern = format!("^{}/", owner.to_string().replace('.', r"\."));
    store.search(&HashMap::from([("pattern", pattern.as_str())]))
}

#[cfg(windows)]
fn full_name(entry: &Entry) -> Result<String> {
    entry.get_attributes()?.remove("target_name").ok_or(Error::NoEntry)
}

#[cfg(target_os = "macos")]
fn system() -> Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

/// The search of macOS finds only an exact service, so the service is what all our entries share.
#[cfg(target_os = "macos")]
fn entry(store: &Arc<CredentialStore>, name: &Name) -> Result<Entry> {
    store.build(&name.owner.to_string(), &name.account(), None)
}

#[cfg(target_os = "macos")]
fn search(store: &Arc<CredentialStore>, owner: &Owner) -> Result<Vec<Entry>> {
    store.search(&HashMap::from([("service", owner.to_string().as_str())]))
}

#[cfg(target_os = "macos")]
fn full_name(entry: &Entry) -> Result<String> {
    let (service, account) = entry.get_specifiers().ok_or(Error::NoEntry)?;
    Ok(format!("{service}/{account}"))
}

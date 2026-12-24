//! Against the real vault of this computer. Every test has an identifier of its own, `test-<random id>`,
//! and takes its entries away, also when it fails.

use std::sync::Arc;

use super::{made_up_token, secret, shown, wait};
use crate::secrets::name::{Owner, random_id};
use crate::secrets::shelf::{Shelf, SystemShelf};
use crate::secrets::{Cleanup, MAX_UNITS, SecretError, SecretKind, Vault};

pub struct TestVault {
    pub identifier: String,
    pub vault: Vault,
}

impl TestVault {
    pub fn new() -> Self {
        let identifier = format!("test-{}", random_id().unwrap());
        Self { vault: Vault::open(&identifier).unwrap(), identifier }
    }

    /// What the app sees after a new start.
    fn again(&self) -> Vault {
        Vault::open(&self.identifier).unwrap()
    }

    fn clean_up(&self) -> Result<(), SecretError> {
        let shelf = SystemShelf::open()?;
        let removals: Vec<_> = shelf.names(&Owner::new(&self.identifier)?)?.iter().map(|name| shelf.remove(name)).collect();
        Ok(removals.into_iter().collect::<keyring_core::Result<()>>()?)
    }

    fn save(&self, value: &str) -> String {
        wait(self.vault.save(SecretKind::Supabase, &secret(value))).unwrap()
    }
}

impl Drop for TestVault {
    fn drop(&mut self) {
        // Wait for work that is still in line, so that nothing is written after the cleaning.
        let _ = wait(self.vault.list());
        // A panic during another panic would end the whole run, and the other tests could not clean up.
        if let Err(error) = self.clean_up() {
            eprintln!("entries of {} may still be in the vault: {error}", self.identifier);
        }
    }
}

#[test]
fn saves_reads_replaces_and_removes() {
    let test = TestVault::new();
    let old = test.save(&made_up_token());
    assert_eq!(shown(&wait(test.again().read(&old)).unwrap()), made_up_token());

    let new = test.save("another-token");
    assert_eq!(shown(&wait(test.vault.read(&old)).unwrap()), made_up_token());
    wait(test.vault.remove(&old)).unwrap();
    assert_eq!(wait(test.vault.read(&old)).unwrap_err(), SecretError::NotFound);
    assert_eq!(shown(&wait(test.vault.read(&new)).unwrap()), "another-token");
    wait(test.vault.remove(&old)).unwrap();
}

#[test]
fn keeps_the_longest_value_whole() {
    let test = TestVault::new();
    let longest = "a1".repeat(MAX_UNITS / 2);
    assert_eq!(shown(&wait(test.vault.read(&test.save(&longest))).unwrap()), longest);
}

#[test]
fn lists_and_cleans_up_only_the_entries_of_one_app() {
    let (test, other) = (TestVault::new(), TestVault::new());
    let (in_use, leftover, foreign) = (test.save("in-use"), test.save("leftover"), other.save("foreign"));
    let mut both = [in_use.clone(), leftover.clone()];
    both.sort();

    let after_a_crash = test.again();
    let mut listed = wait(after_a_crash.list()).unwrap();
    listed.sort();
    assert_eq!(listed, both);
    assert_eq!(wait(after_a_crash.remove_leftovers(Some(vec![in_use.clone()]))).unwrap(), Cleanup::Done { removed: 1, failed: 0 });
    assert_eq!(wait(after_a_crash.list()).unwrap(), [in_use]);
    assert_eq!(shown(&wait(other.vault.read(&foreign)).unwrap()), "foreign");
}

#[test]
fn two_callers_at_once_both_get_what_they_asked_for() {
    const ROUNDS: usize = 5;
    let test = Arc::new(TestVault::new());
    let shared = test.save("shared-token");
    let callers: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|caller| {
            let (test, shared) = (Arc::clone(&test), shared.clone());
            std::thread::spawn(move || {
                for round in 0..ROUNDS {
                    let value = format!("{caller}-{round}");
                    // Both calls are in line before the first is done. The fake store checks the order itself.
                    let name = test.save(&value);
                    let (reading, removing) = (test.vault.read(&name), test.vault.remove(&name));
                    assert_eq!(shown(&wait(reading).unwrap()), value);
                    wait(removing).unwrap();
                    assert_eq!(shown(&wait(test.vault.read(&shared)).unwrap()), "shared-token");
                }
            })
        })
        .collect();
    for caller in callers {
        caller.join().unwrap();
    }
    assert_eq!(wait(test.vault.list()).unwrap(), [shared]);
}

/// The default would copy the entry to other computers of the same person.
#[test]
#[cfg(windows)]
fn windows_keeps_the_entry_on_this_computer() {
    use std::collections::HashMap;
    let test = TestVault::new();
    let name = test.save(&made_up_token());
    let store: Arc<keyring_core::CredentialStore> = windows_native_keyring_store::Store::new().unwrap();
    let entry = store.build("", "", Some(&HashMap::from([("target", name.as_str())]))).unwrap();
    assert_eq!(entry.get_attributes().unwrap()["persistence"], "Local");
}

/// Every test vault has a thread of its own, so these change entries at the same moment, as other programs do.
/// Without `Sure` Windows loses about one in fifty, so this fails only now and then without it.
/// The tests with a store that forgets are the ones that prove it.
#[test]
fn no_change_is_lost_while_others_change_their_entries() {
    const OTHERS: usize = 4;
    const ROUNDS: usize = 5;
    let others = (0..OTHERS).map(|_| {
        std::thread::spawn(|| {
            let test = TestVault::new();
            let names: Vec<_> = (0..ROUNDS).map(|round| test.save(&format!("token-{round}"))).collect();
            wait(test.vault.remove(&names[0])).unwrap();
            let mut left = wait(test.vault.list()).unwrap();
            left.sort();
            let mut expected = names[1..].to_vec();
            expected.sort();
            assert_eq!(left, expected);
        })
    });
    for other in others.collect::<Vec<_>>() {
        other.join().unwrap();
    }
}

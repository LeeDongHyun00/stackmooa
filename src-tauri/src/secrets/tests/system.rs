//! Against the real vault of this computer. Every test has an identifier of its own, `test-<random id>`,
//! and takes its entries away, also when it fails. The tests take turns, see `alone`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use super::{made_up_token, secret, shown, wait};
use crate::secrets::name::{Name, Owner, random_id};
use crate::secrets::shelf::{Shelf, Sure, SystemShelf};
use crate::secrets::{Cleanup, MAX_UNITS, SecretError, SecretKind, Vault};

/// To be held by every test that writes to the real vault, for as long as it runs. If two tests change entries at the same moment,
/// Windows sometimes undoes a change that one of them finished long before, and that test fails for no fault of the app.
pub fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    // A test that failed has cleaned up before it let go.
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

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
        let cleaned = self.clean_up();
        // A panic during another panic would end the whole run, and the other tests could not clean up.
        if !thread::panicking() {
            cleaned.unwrap();
        }
    }
}

#[test]
fn saves_reads_replaces_and_removes() {
    let _alone = alone();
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
    let _alone = alone();
    let test = TestVault::new();
    let longest = "a1".repeat(MAX_UNITS / 2);
    assert_eq!(shown(&wait(test.vault.read(&test.save(&longest))).unwrap()), longest);
}

#[test]
fn lists_and_cleans_up_only_the_entries_of_one_app() {
    let _alone = alone();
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
    let _alone = alone();
    const ROUNDS: usize = 5;
    let test = Arc::new(TestVault::new());
    let shared = test.save("shared-token");
    let callers: Vec<_> = ["first", "second"]
        .into_iter()
        .map(|caller| {
            let (test, shared) = (Arc::clone(&test), shared.clone());
            thread::spawn(move || {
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
    let _alone = alone();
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
    let _alone = alone();
    const OTHERS: usize = 4;
    const ROUNDS: usize = 5;
    let others = (0..OTHERS).map(|_| {
        thread::spawn(|| {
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

/// Lets the callers of one test change the vault one after the other. Without it a caller that was held up in the middle
/// of a change sometimes undid what others had finished long before (about 1 of 15 runs). Windows does that, and
/// one app with one thread never does it to itself.
struct InTurn(SystemShelf);

static CHANGE: Mutex<()> = Mutex::new(());

impl Shelf for InTurn {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        let _turn = CHANGE.lock().unwrap();
        self.0.write(name, value)
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.0.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        let _turn = CHANGE.lock().unwrap();
        self.0.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.0.names(owner)
    }
}

/// How far a save is.
const BEGUN: u8 = 1;
const WRITTEN: u8 = 2;

/// Says how far the save of each value is.
struct Watched {
    shelf: Sure<InTurn>,
    saves: Arc<Mutex<HashMap<String, Arc<AtomicU8>>>>,
}

impl Watched {
    fn tell(&self, value: &str, how_far: u8) {
        self.saves.lock().unwrap()[value].store(how_far, Ordering::SeqCst);
    }
}

impl Shelf for Watched {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        self.tell(value, BEGUN);
        self.shelf.write(name, value)?;
        self.tell(value, WRITTEN);
        Ok(())
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        self.shelf.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

/// Two saves stand in line, and the caller of each goes away at a random moment. In every third round the first caller waits
/// for the answer until then, so that some get their name in the last moment. Whatever happens, exactly the entries stay
/// whose names somebody got.
///
/// `cargo test --lib saves_given_up_at_any_moment -- --ignored --nocapture`
#[test]
#[ignore = "takes half a minute and writes to the real vault all the time"]
fn saves_given_up_at_any_moment_leave_nothing_in_the_real_vault() {
    let _alone = alone();
    const CALLERS: u64 = 10;
    const ROUNDS: u64 = 40;
    // One save takes 150 ms or a little more.
    const LONGEST_MS: u64 = 450;
    const SEED: u64 = 20_261_225;
    let callers: Vec<_> = (0..CALLERS).map(|caller| thread::spawn(move || give_up_saves(SEED + caller, ROUNDS, LONGEST_MS))).collect();
    // All of them clean up before the first failure ends the test.
    let counts: Vec<_> = callers.into_iter().map(thread::JoinHandle::join).collect();
    let counts: Vec<_> = counts.into_iter().map(Result::unwrap).collect();
    let [before, during, after, heard] = std::array::from_fn(|moment| counts.iter().map(|of_one| of_one[moment]).sum::<usize>());
    println!(
        "seed {SEED}: {} saves given up: {before} before they began, {during} while they ran, {after} after the answer; {heard} got their name",
        before + during + after
    );
    assert!([before, during, after].iter().all(|moment| *moment >= 20) && before + during + after >= 600);
}

fn give_up_saves(seed: u64, rounds: u64, longest_ms: u64) -> [usize; 4] {
    let Sure { shelf: system, pause } = SystemShelf::open().unwrap();
    let saves = Arc::default();
    let watched = Watched { shelf: Sure { shelf: InTurn(system), pause }, saves: Arc::clone(&saves) };
    let identifier = format!("test-{}", random_id().unwrap());
    let test = TestVault { vault: Vault::with_shelf(&identifier, Box::new(watched)).unwrap(), identifier };
    let vault = &test.vault;
    let mut dice = seed;
    let mut counts = [0; 4];
    for round in 0..rounds {
        let mut waiting: Vec<_> = (0..2)
            .map(|place| {
                // Numbers of a simple generator (SplitMix64), the same in every run
                dice = dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mixed = (dice ^ (dice >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                let at = Duration::from_micros((mixed ^ (mixed >> 27)) % (longest_ms * 1000));
                let value = format!("value-{round}-{place}");
                let how_far = Arc::new(AtomicU8::new(0));
                saves.lock().unwrap().insert(value.clone(), Arc::clone(&how_far));
                (at, how_far, vault.save(SecretKind::Ai, &secret(&value)), place == 0 && round % 3 == 0)
            })
            .collect();
        waiting.sort_by_key(|(at, ..)| *at);
        let start = std::time::Instant::now();
        let mut heard = Vec::new();
        for (at, how_far, saving, is_awaited) in waiting {
            let left = at.saturating_sub(start.elapsed());
            if is_awaited {
                let name = tauri::async_runtime::block_on(async { tokio::time::timeout(left, saving).await });
                if let Ok(name) = name {
                    heard.push(name.unwrap());
                    counts[3] += 1;
                    continue;
                }
            } else {
                thread::sleep(left);
                drop(saving);
            }
            counts[usize::from(how_far.load(Ordering::SeqCst))] += 1;
        }
        // The first is in line behind the saves, the second behind the removals.
        wait(vault.list()).unwrap();
        assert_eq!(wait(vault.list()).unwrap(), heard, "round {round}, seed {seed}");
        for name in heard {
            wait(vault.remove(&name)).unwrap();
        }
    }
    counts
}

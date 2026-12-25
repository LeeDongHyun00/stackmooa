//! What the vault does when the store fails, waits or holds foreign entries. The store is a fake one behind the real worker.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use keyring_core::Error;

use super::{APP, FakeShelf, Slow, made_up_token, secret, shown, wait};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ErrorCode};
use crate::secrets::name::{Name, Owner};
use crate::secrets::shelf::{PAUSE, Shelf, Sure, SystemShelf};
use crate::secrets::{Cleanup, Held, SecretError, SecretKind, Vault};

fn foreign_names() -> Vec<String> {
    let id = "0".repeat(32);
    vec![
        format!("StackMooa/io.example.app.test/supabase/{id}"),
        format!("StackMooa/io-example-app/supabase/{id}"),
        format!("StackMooa/supabase/{id}"),
        format!("Other/StackMooa/{APP}/supabase/{id}"),
        format!("StackMooa/{APP}/supabase/{id}/more"),
        format!("StackMooa/{APP}/something/{id}"),
        format!("StackMooa/{APP}/supabase/{}", &id[1..]),
        "git:https://example.com".to_owned(),
    ]
}

#[test]
fn names_say_app_kind_and_nothing_else() {
    let vault = FakeShelf::default().vault();
    for (kind, word) in [
        (Provider::Supabase.into(), "supabase"),
        (Provider::Vercel.into(), "vercel"),
        (SecretKind::Discord, "discord"),
        (SecretKind::Slack, "slack"),
        (SecretKind::Ai, "ai"),
    ] {
        let name = wait(vault.save(kind, &secret(&made_up_token()))).unwrap();
        let id = name.strip_prefix(&format!("StackMooa/{APP}/{word}/")).unwrap();
        assert!(id.len() == 32 && id.chars().all(|letter| letter.is_ascii_hexdigit()), "{name}");
    }
}

#[test]
fn an_identifier_that_would_break_the_names_is_refused() {
    for identifier in ["", "a/b", "a b", ".*|"] {
        assert!(matches!(Vault::with_shelf(identifier, Box::new(FakeShelf::default())), Err(SecretError::Internal(_))), "{identifier}");
    }
}

#[test]
fn replacing_never_overwrites() {
    let shelf = FakeShelf::default();
    let vault = shelf.vault();
    let old = wait(vault.save(SecretKind::Vercel, &secret("old-token"))).unwrap();
    let new = wait(vault.save(SecretKind::Vercel, &secret("new-token"))).unwrap();
    assert_eq!((shelf.entries()[&old].as_str(), shelf.entries()[&new].as_str()), ("old-token", "new-token"));
}

/// Locked, refused by the person and everything unknown: the token may still be there.
#[test]
fn only_a_missing_entry_means_that_a_token_is_gone() {
    let shelf = FakeShelf::default();
    let vault = shelf.vault();
    let name = wait(vault.save(SecretKind::Supabase, &secret(&made_up_token()))).unwrap();
    let failures: [fn() -> Error; 6] = [
        || Error::NoStorageAccess("locked".into()),
        || Error::PlatformFailure("User canceled the operation.".into()),
        || Error::BadEncoding(vec![0xff]),
        || Error::BadDataFormat(vec![0xff], "odd".into()),
        || Error::NoDefaultStore,
        || Error::NotSupportedByStore("search".to_owned()),
    ];
    for failure in failures {
        shelf.fail_with(failure);
        let errors = [
            wait(vault.save(SecretKind::Supabase, &secret("another"))).unwrap_err(),
            wait(vault.read(&name)).unwrap_err(),
            wait(vault.remove(&name)).unwrap_err(),
            wait(vault.list()).unwrap_err(),
            wait(vault.remove_leftovers(Some(Vec::new()))).unwrap_err(),
        ];
        for error in errors {
            assert!(matches!(error, SecretError::Unavailable(_)), "{error}");
            let shown = AppError::from(error);
            assert_eq!((shown.code, shown.message.key.as_str(), shown.retryable), (ErrorCode::SecretStoreUnavailable, "error.secret_store_unavailable", true));
        }
    }
    shelf.work_again();
    assert_eq!(shown(&wait(vault.read(&name)).unwrap()), made_up_token());
    assert_eq!(shelf.entries().len(), 1);

    wait(vault.remove(&name)).unwrap();
    assert_eq!(wait(vault.read(&name)).unwrap_err(), SecretError::NotFound);
    wait(vault.remove(&name)).unwrap();
}

#[test]
fn says_why_the_store_cannot_be_used() {
    let shelf = FakeShelf::default();
    shelf.fail_with(|| Error::NoStorageAccess("the keychain is locked".into()));
    let error = wait(shelf.vault().list()).unwrap_err();
    assert_eq!(error.to_string(), "the secure storage can't be used: the keychain is locked");
}

#[test]
fn never_touches_an_entry_that_is_not_ours() {
    let shelf = FakeShelf::default();
    for name in foreign_names() {
        shelf.put(&name, "foreign");
    }
    let vault = shelf.vault();
    for name in foreign_names() {
        assert_eq!(wait(vault.read(&name)).unwrap_err(), SecretError::NotOurs, "{name}");
        assert_eq!(wait(vault.remove(&name)).unwrap_err(), SecretError::NotOurs, "{name}");
    }
    assert!(shelf.calls().is_empty());
    assert_eq!(wait(vault.list()).unwrap(), Vec::<String>::new());
    assert_eq!(wait(vault.remove_leftovers(Some(Vec::new()))).unwrap(), Cleanup::Done { removed: 0, failed: 0 });
    assert_eq!(shelf.entries().len(), foreign_names().len());
}

/// Two entries in use, one leftover and an AI key, all from an earlier start.
fn after_a_crash() -> (FakeShelf, Vec<String>, String, String) {
    let shelf = FakeShelf::default();
    let before = shelf.vault();
    let save = |kind| wait(before.save(kind, &secret(&made_up_token()))).unwrap();
    let in_use = vec![save(SecretKind::Supabase), save(SecretKind::Discord)];
    let (leftover, ai) = (save(SecretKind::Vercel), save(SecretKind::Ai));
    (shelf, in_use, leftover, ai)
}

#[test]
fn removes_only_what_no_row_refers_to() {
    let (shelf, in_use, leftover, ai) = after_a_crash();
    let vault = shelf.vault();
    // Saved in this start; its row is on its way.
    let fresh = wait(vault.save(SecretKind::Vercel, &secret(&made_up_token()))).unwrap();
    assert_eq!(wait(vault.remove_leftovers(Some(in_use.clone()))).unwrap(), Cleanup::Done { removed: 1, failed: 0 });
    let left = shelf.entries();
    assert!(!left.contains_key(&leftover) && left.len() == 4);
    assert!(in_use.iter().chain([&fresh, &ai]).all(|name| left.contains_key(name)));
}

#[test]
fn removes_nothing_without_the_complete_list() {
    let (shelf, ..) = after_a_crash();
    assert_eq!(wait(shelf.vault().remove_leftovers(None)).unwrap(), Cleanup::ListUnknown);
    assert_eq!(shelf.entries().len(), 4);
}

/// A store that lists but doesn't let go, as macOS does with entries of a build that was signed differently.
#[test]
fn counts_the_leftovers_that_could_not_be_removed() {
    let (shelf, in_use, ..) = after_a_crash();
    let (calls, inner) = (AtomicUsize::new(0), shelf.clone());
    let refuse_after_the_list = move || {
        if calls.fetch_add(1, Ordering::Relaxed) == 1 {
            inner.fail_with(|| Error::PlatformFailure("refused".into()));
        }
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(shelf.clone(), Box::new(refuse_after_the_list)))).unwrap();
    assert_eq!(wait(vault.remove_leftovers(Some(in_use))).unwrap(), Cleanup::Done { removed: 0, failed: 1 });
    assert_eq!(shelf.entries().len(), 4);
}

/// One entry that doesn't let go keeps none of the others.
#[test]
fn goes_on_after_a_leftover_that_could_not_be_removed() {
    let (shelf, _, first, _) = after_a_crash();
    let second = wait(shelf.vault().save(SecretKind::Slack, &secret("token"))).unwrap();
    let (calls, inner) = (AtomicUsize::new(0), shelf.clone());
    // The list, then the removals: only the first of them is refused.
    let refuse_once = move || match calls.fetch_add(1, Ordering::Relaxed) {
        1 => inner.fail_with(|| Error::PlatformFailure("refused".into())),
        _ => inner.work_again(),
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(shelf.clone(), Box::new(refuse_once)))).unwrap();
    assert_eq!(wait(vault.remove_leftovers(Some(Vec::new()))).unwrap(), Cleanup::Done { removed: 3, failed: 1 });
    // Sorted by name, a Discord entry comes first.
    let left = shelf.entries();
    assert!(!left.contains_key(&first) && !left.contains_key(&second));
    assert_eq!(left.len(), 2);
}

#[test]
fn works_in_the_order_of_the_calls_and_one_at_a_time() {
    let shelf = FakeShelf::default();
    let running = Arc::new(AtomicUsize::new(0));
    let alone = Arc::clone(&running);
    let slow = move || {
        assert_eq!(alone.fetch_add(1, Ordering::SeqCst), 0);
        std::thread::sleep(Duration::from_millis(1));
        alone.fetch_sub(1, Ordering::SeqCst);
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(shelf.clone(), Box::new(slow)))).unwrap();
    let saves: Vec<_> = (0..20).map(|number| vault.save(SecretKind::Vercel, &secret(&format!("token-{number}")))).collect();
    // The last answer is awaited first; the order is that of the calls all the same.
    for save in saves.into_iter().rev() {
        wait(save).unwrap();
    }
    assert_eq!(shelf.calls(), (0..20).map(|number| format!("write token-{number}")).collect::<Vec<_>>());
}

#[test]
fn a_dialog_of_the_system_holds_up_nobody_else() {
    let (answer, dialog) = mpsc::channel::<()>();
    let (opened, is_open) = mpsc::channel::<()>();
    let ask = move || {
        opened.send(()).unwrap();
        dialog.recv().unwrap();
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(FakeShelf::default(), Box::new(ask)))).unwrap();
    let reading = vault.save(SecretKind::Vercel, &secret(&made_up_token()));
    is_open.recv().unwrap();

    // The dialog is open. This thread goes on, and so do the held tokens.
    let held = Held::default();
    let check_id = held.hold(Provider::Vercel, secret(&made_up_token()), 0).unwrap();
    assert!(held.take(&check_id, 1).is_ok());
    let waiting = wait(async { tokio::time::timeout(Duration::from_millis(20), vault.list()).await });
    assert!(waiting.is_err());

    answer.send(()).unwrap();
    assert!(wait(reading).is_ok());
}

#[test]
fn says_so_when_the_worker_is_gone() {
    let vault = Vault::with_shelf(APP, Box::new(Slow(FakeShelf::default(), Box::new(|| panic!("the store broke"))))).unwrap();
    for _ in 0..2 {
        assert_eq!(wait(vault.list()).unwrap_err(), SecretError::Stopped);
    }
}

#[test]
fn tells_the_window_what_happened() {
    let told = |error: SecretError| {
        let shown = AppError::from(error);
        assert!(!shown.retryable, "trying again doesn't help");
        (shown.code, shown.message.key)
    };
    assert_eq!(told(SecretError::Stopped), (ErrorCode::SecretStoreUnavailable, "error.secret_store_unavailable".to_owned()));
    assert_eq!(told(SecretError::Saved), (ErrorCode::Internal, "error.internal".to_owned()));
    assert_eq!(told(SecretError::Internal("odd")), (ErrorCode::Internal, "error.internal".to_owned()));
    // The first of two clicks may still fail.
    assert!(AppError::from(SecretError::BeingSaved).retryable);
    assert_eq!(told(SecretError::NotFound), (ErrorCode::NotFound, "error.not_found".to_owned()));
    assert_eq!(told(SecretError::Expired), (ErrorCode::Expired, "error.expired".to_owned()));
    assert_eq!(told(SecretError::NotOurs), (ErrorCode::Internal, "error.internal".to_owned()));
}

#[test]
fn says_what_kind_of_refusal_it_was() {
    let texts = [
        Error::TooLong("password".to_owned(), 2_560),
        Error::Invalid("target".to_owned(), "odd".to_owned()),
        Error::NoDefaultStore,
        Error::NotSupportedByStore("search".to_owned()),
    ]
    .map(|error| SecretError::from(error).to_string());
    let different: std::collections::HashSet<_> = texts.iter().collect();
    assert_eq!(different.len(), texts.len(), "{texts:?}");
    assert!(texts.iter().all(|text| !text.contains("odd") && !text.contains("request was refused")), "{texts:?}");
}

/// A store whose looking fails from the first write on, as long as `is_broken` says so.
struct Blind {
    shelf: FakeShelf,
    is_broken: Arc<AtomicBool>,
    can_remove: bool,
}

impl Blind {
    fn vault(shelf: &FakeShelf, can_remove: bool) -> (Vault, Arc<AtomicBool>) {
        let is_broken = Arc::new(AtomicBool::new(true));
        let blind = Self { shelf: shelf.clone(), is_broken: Arc::clone(&is_broken), can_remove };
        (Vault::with_shelf(APP, Box::new(Sure { shelf: blind, pause: Duration::ZERO })).unwrap(), is_broken)
    }

    fn look(&self) -> keyring_core::Result<()> {
        if self.is_broken.load(Ordering::SeqCst) { Err(Error::NoStorageAccess("locked meanwhile".into())) } else { Ok(()) }
    }
}

impl Shelf for Blind {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        self.shelf.write(name, value)
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.look()?;
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        if !self.can_remove {
            self.look()?;
        }
        self.shelf.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

/// Nobody would ever learn its name, and an AI key would stay for good.
#[test]
fn a_failed_save_leaves_no_entry_behind() {
    let shelf = FakeShelf::default();
    let (vault, _) = Blind::vault(&shelf, true);
    let error = wait(vault.save(SecretKind::Ai, &secret("ai-key"))).unwrap_err();
    assert_eq!(error, SecretError::Unavailable("locked meanwhile".to_owned()));
    assert_eq!(shelf.calls()[0], "write ai-key");
    assert!(shelf.entries().is_empty());
}

#[test]
fn removes_the_entry_of_a_failed_save_as_soon_as_the_store_works_again() {
    let again: [fn(&Vault) -> usize; 3] = [
        |vault| wait(vault.save(SecretKind::Ai, &secret("second"))).map(|_| 1).unwrap(),
        |vault| wait(vault.remove_leftovers(Some(Vec::new()))).map(|_| 0).unwrap(),
        |vault| wait(vault.remove_leftovers(None)).map(|_| 0).unwrap(),
    ];
    for use_again in again {
        let shelf = FakeShelf::default();
        let (vault, is_broken) = Blind::vault(&shelf, false);
        assert!(wait(vault.save(SecretKind::Ai, &secret("first"))).is_err());
        wait(vault.list()).unwrap();
        assert_eq!(shelf.entries().len(), 1);
        is_broken.store(false, Ordering::SeqCst);
        let expected = use_again(&vault);
        wait(vault.list()).unwrap();
        let left: Vec<_> = shelf.entries().into_values().collect();
        assert_eq!(left, ["second"][..expected]);
    }
}

/// Lists and writes, but doesn't let go of these values.
struct Clinging {
    shelf: FakeShelf,
    to: Arc<Mutex<Vec<&'static str>>>,
}

impl Clinging {
    fn vault(shelf: &FakeShelf, to: &[&'static str]) -> (Vault, Arc<Mutex<Vec<&'static str>>>) {
        let to = Arc::new(Mutex::new(to.to_vec()));
        (Vault::with_shelf(APP, Box::new(Self { shelf: shelf.clone(), to: Arc::clone(&to) })).unwrap(), to)
    }
}

impl Shelf for Clinging {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        self.shelf.write(name, value)
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        let value = self.shelf.entries().get(&name.to_string()).cloned().unwrap_or_default();
        if self.to.lock().unwrap().contains(&value.as_str()) {
            return Err(Error::PlatformFailure("refused".into()));
        }
        self.shelf.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

/// Saves, and goes before looking at the answer.
fn save_for_nobody(vault: &Vault, kind: SecretKind, value: &str) {
    let saving = vault.save(kind, &secret(value));
    wait(vault.list()).unwrap();
    drop(saving);
    wait(vault.list()).unwrap();
}

/// "Nothing failed" would tell the person that a key they gave up is gone.
#[test]
fn a_cleaning_counts_the_entries_nobody_got_the_name_of() {
    let shelf = FakeShelf::default();
    let (vault, clings) = Clinging::vault(&shelf, &["token", "ai-key"]);
    save_for_nobody(&vault, SecretKind::Vercel, "token");
    save_for_nobody(&vault, SecretKind::Ai, "ai-key");
    let clean = || wait(vault.remove_leftovers(Some(Vec::new()))).unwrap();
    assert_eq!([clean(), clean()], [Cleanup::Done { removed: 0, failed: 2 }; 2]);
    assert_eq!(shelf.entries().len(), 2);
    clings.lock().unwrap().clear();
    assert_eq!([clean(), clean()], [Cleanup::Done { removed: 2, failed: 0 }, Cleanup::Done { removed: 0, failed: 0 }]);
    // What is gone isn't asked for again.
    let asked = shelf.calls().len();
    wait(vault.save(SecretKind::Vercel, &secret("next"))).unwrap();
    wait(vault.list()).unwrap();
    assert_eq!(shelf.calls()[asked..], ["write next", "names"]);
    wait(vault.remove(&wait(vault.list()).unwrap()[0])).unwrap();
    assert!(shelf.entries().is_empty());
}

#[test]
fn an_entry_that_stays_keeps_none_of_the_others() {
    for lets_go in ["first", "second"] {
        let shelf = FakeShelf::default();
        let (vault, clings) = Clinging::vault(&shelf, &["first", "second"]);
        save_for_nobody(&vault, SecretKind::Ai, "first");
        save_for_nobody(&vault, SecretKind::Ai, "second");
        clings.lock().unwrap().retain(|value| *value != lets_go);
        for _ in 0..2 {
            wait(vault.save(SecretKind::Ai, &secret("other"))).unwrap();
        }
        wait(vault.list()).unwrap();
        let left: Vec<_> = shelf.entries().into_values().filter(|value| value != "other").collect();
        assert_eq!(left, [if lets_go == "first" { "second" } else { "first" }]);
    }
}

/// The caller stops waiting while the value is being written.
#[test]
fn an_entry_whose_name_nobody_got_goes_again() {
    let (opened, is_open) = mpsc::channel::<()>();
    let (answer, dialog) = mpsc::channel::<()>();
    let shelf = FakeShelf::default();
    let first = AtomicBool::new(true);
    let hold_the_first = move || {
        if first.swap(false, Ordering::SeqCst) {
            opened.send(()).unwrap();
            dialog.recv().unwrap();
        }
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(shelf.clone(), Box::new(hold_the_first)))).unwrap();
    let saving = vault.save(SecretKind::Ai, &secret("ai-key"));
    is_open.recv().unwrap();
    drop(saving);
    answer.send(()).unwrap();
    assert_eq!(wait(vault.list()).unwrap(), Vec::<String>::new());
    assert_eq!(shelf.calls()[0], "write ai-key");
}

/// The vault has answered, but the caller goes before looking at the answer.
#[test]
fn an_entry_whose_name_nobody_read_goes_again() {
    for is_polled in [false, true] {
        let shelf = FakeShelf::default();
        let (go_on, held) = mpsc::channel::<()>();
        let hold = move || {
            let _ = held.recv();
        };
        let vault = Vault::with_shelf(APP, Box::new(Slow(shelf.clone(), Box::new(hold)))).unwrap();
        let mut saving = Box::pin(vault.save(SecretKind::Ai, &secret("ai-key")));
        if is_polled {
            assert!(saving.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending());
        }
        drop(go_on);
        wait(vault.list()).unwrap();
        assert!(!shelf.entries().is_empty());
        drop(saving);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !shelf.entries().is_empty() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(shelf.entries().is_empty(), "looked before: {is_polled}");
    }
}

#[test]
fn an_entry_whose_name_was_read_stays() {
    let shelf = FakeShelf::default();
    let vault = shelf.vault();
    let mut saving = Box::pin(vault.save(SecretKind::Ai, &secret("ai-key")));
    let name = wait(saving.as_mut()).unwrap();
    drop(saving);
    assert_eq!(wait(vault.list()).unwrap(), [name]);
}

/// Five questions from macOS after one refusal would be four too many.
#[test]
fn asks_a_store_that_refuses_only_once_and_says_why() {
    let shelf = FakeShelf::default();
    let name = wait(shelf.vault().save(SecretKind::Vercel, &secret("token"))).unwrap();
    let vault = Vault::with_shelf(APP, Box::new(Sure { shelf: shelf.clone(), pause: Duration::ZERO })).unwrap();
    shelf.fail_with(|| Error::PlatformFailure("User canceled the operation.".into()));
    let refused = SecretError::Unavailable("User canceled the operation.".to_owned());
    let count = |word: &str| shelf.calls().iter().filter(|call| call.starts_with(word)).count();
    assert_eq!(wait(vault.remove(&name)).unwrap_err(), refused);
    assert_eq!(count("remove"), 1);
    assert_eq!(wait(vault.save(SecretKind::Vercel, &secret("other"))).unwrap_err(), refused);
    assert_eq!(count("write other"), 1);
}

/// On macOS each question can be one more dialog.
#[test]
fn a_store_that_refuses_every_save_is_asked_once_for_each() {
    let shelf = FakeShelf::default();
    let vault = shelf.vault();
    shelf.fail_with(|| Error::PlatformFailure("User canceled the operation.".into()));
    let mut asked = 0;
    let mut questions = |work: &dyn Fn()| {
        work();
        let before = std::mem::replace(&mut asked, shelf.calls().len());
        asked - before
    };
    let save = || assert!(wait(vault.save(SecretKind::Ai, &secret("token"))).is_err());
    assert_eq!([(); 5].map(|()| questions(&save)), [1; 5]);
    assert_eq!(questions(&|| assert!(wait(vault.remove_leftovers(Some(Vec::new()))).is_err())), 1);
    assert_eq!(questions(&|| assert!(wait(vault.remove_leftovers(None)).is_err())), 1);
}

/// Keeps something else than what it was given.
struct Garbling(FakeShelf);

impl Shelf for Garbling {
    fn write(&self, name: &Name, _: &str) -> keyring_core::Result<()> {
        self.0.write(name, "something else")
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.0.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        self.0.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.0.names(owner)
    }
}

#[test]
fn only_the_same_value_counts_as_saved() {
    let shelf = FakeShelf::default();
    let vault = Vault::with_shelf(APP, Box::new(Sure { shelf: Garbling(shelf.clone()), pause: Duration::ZERO })).unwrap();
    assert!(matches!(wait(vault.save(SecretKind::Vercel, &secret("token"))), Err(SecretError::Unavailable(_))));
    assert_eq!(wait(vault.remove_leftovers(Some(Vec::new()))).unwrap(), Cleanup::Done { removed: 1, failed: 0 });
    assert!(shelf.entries().is_empty());
}

/// On macOS a read could open a dialog for nobody. A change is still made.
#[test]
fn skips_a_read_nobody_waits_for_any_more() {
    let (answer, dialog) = mpsc::channel::<()>();
    let shelf = FakeShelf::default();
    let (calls, first) = (shelf.clone(), AtomicBool::new(true));
    let hold_the_first = move || {
        if first.swap(false, Ordering::SeqCst) {
            dialog.recv().unwrap();
        }
    };
    let vault = Vault::with_shelf(APP, Box::new(Slow(shelf, Box::new(hold_the_first)))).unwrap();
    let name = format!("StackMooa/{APP}/vercel/{}", "0".repeat(32));
    let holding = vault.list();
    drop(vault.read(&name));
    drop(vault.list());
    // Nobody would learn the name.
    drop(vault.save(SecretKind::Ai, &secret("ai-key")));
    let gone = format!("StackMooa/{APP}/vercel/{}", "1".repeat(32));
    drop(vault.remove(&gone));
    drop(vault.remove_leftovers(Some(Vec::new())));
    answer.send(()).unwrap();
    wait(holding).unwrap();
    // The last call is in line behind all the others.
    assert_eq!(wait(vault.read(&name)).unwrap_err(), SecretError::NotFound);
    assert_eq!(calls.calls(), ["names".to_owned(), format!("remove {gone}"), "names".to_owned(), format!("read {name}")]);
}

/// Reports success, shows the value for a moment and then loses it, once. That is how Windows loses a change when
/// another program finishes its own a little later.
struct Fading {
    shelf: FakeShelf,
    written: Mutex<Option<Instant>>,
    has_lost: AtomicBool,
}

impl Fading {
    const MOMENT: Duration = Duration::from_millis(50);

    fn fade(&self, name: &Name) {
        let is_over = self.written.lock().unwrap().is_some_and(|since| since.elapsed() >= Self::MOMENT);
        if is_over && !self.has_lost.swap(true, Ordering::SeqCst) {
            self.shelf.remove(name).unwrap();
        }
    }
}

impl Shelf for Fading {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        *self.written.lock().unwrap() = Some(Instant::now());
        self.shelf.write(name, value)
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.fade(name);
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        self.shelf.remove(name)
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

/// Without the pause every look comes too early. Then the real vault loses changes, and hardly a test notices.
#[test]
fn waits_long_enough_to_see_a_change_that_is_lost_a_moment_later() {
    let shelf = FakeShelf::default();
    let pause = SystemShelf::open().unwrap().pause;
    assert_eq!(pause, PAUSE);
    let fading = Fading { shelf: shelf.clone(), written: Mutex::new(None), has_lost: AtomicBool::new(false) };
    let vault = Vault::with_shelf(APP, Box::new(Sure { shelf: fading, pause })).unwrap();
    let name = wait(vault.save(SecretKind::Vercel, &secret("token"))).unwrap();
    std::thread::sleep(Fading::MOMENT);
    assert_eq!(shown(&wait(vault.read(&name)).unwrap()), "token");
}

/// Windows may report success and lose the change.
struct Forgetful {
    shelf: FakeShelf,
    lost: AtomicUsize,
}

impl Forgetful {
    fn forgets(&self) -> bool {
        self.lost.try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1)).is_ok()
    }

    fn vault(shelf: &FakeShelf, lost: usize) -> Vault {
        let forgetful = Self { shelf: shelf.clone(), lost: AtomicUsize::new(lost) };
        Vault::with_shelf(APP, Box::new(Sure { shelf: forgetful, pause: Duration::ZERO })).unwrap()
    }
}

impl Shelf for Forgetful {
    fn write(&self, name: &Name, value: &str) -> keyring_core::Result<()> {
        if self.forgets() { Ok(()) } else { self.shelf.write(name, value) }
    }

    fn read(&self, name: &Name) -> keyring_core::Result<String> {
        self.shelf.read(name)
    }

    fn remove(&self, name: &Name) -> keyring_core::Result<()> {
        if self.forgets() { Ok(()) } else { self.shelf.remove(name) }
    }

    fn names(&self, owner: &Owner) -> keyring_core::Result<Vec<Name>> {
        self.shelf.names(owner)
    }
}

#[test]
fn does_a_lost_change_again() {
    let shelf = FakeShelf::default();
    let name = wait(Forgetful::vault(&shelf, 2).save(SecretKind::Vercel, &secret("token"))).unwrap();
    assert_eq!(shelf.entries()[&name], "token");
    wait(Forgetful::vault(&shelf, 2).remove(&name)).unwrap();
    assert!(shelf.entries().is_empty());
}

#[test]
fn never_says_saved_or_removed_when_the_change_is_lost() {
    let shelf = FakeShelf::default();
    let vault = Forgetful::vault(&shelf, usize::MAX);
    assert!(matches!(wait(vault.save(SecretKind::Vercel, &secret("token"))), Err(SecretError::Unavailable(_))));
    let name = wait(shelf.vault().save(SecretKind::Vercel, &secret("token"))).unwrap();
    assert!(matches!(wait(vault.remove(&name)), Err(SecretError::Unavailable(_))));
}

/// `logs.rs` tests that a line with such a name passes the app log.
#[test]
fn a_short_name_has_the_kind_and_the_start_of_the_id() {
    let name = Name::parse(&Owner::new(APP).unwrap(), &format!("StackMooa/{APP}/ai/{}", "0a1b2c3d".repeat(4))).unwrap();
    assert_eq!(name.short(), "ai/0a1b2c3d…");
}

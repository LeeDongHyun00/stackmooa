//! What the vault does when the store fails, waits or holds foreign entries. The store is a fake one behind the real worker.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use keyring_core::Error;

use super::{APP, FakeShelf, Slow, made_up_token, secret, shown, wait};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ErrorCode};
use crate::secrets::name::{Name, Owner};
use crate::secrets::shelf::{Shelf, Sure};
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

    // One for the save, one for the list nobody waits for any more.
    answer.send(()).unwrap();
    answer.send(()).unwrap();
    assert!(wait(reading).is_ok());
}

#[test]
fn says_so_when_the_worker_is_gone() {
    let vault = Vault::with_shelf(APP, Box::new(Slow(FakeShelf::default(), Box::new(|| panic!("the store broke"))))).unwrap();
    for _ in 0..2 {
        assert!(matches!(wait(vault.list()), Err(SecretError::Unavailable(_))));
    }
}

#[test]
fn tells_the_window_what_happened() {
    let told = |error: SecretError| {
        let shown = AppError::from(error);
        (shown.code, shown.message.key)
    };
    assert_eq!(told(SecretError::NotFound), (ErrorCode::NotFound, "error.not_found".to_owned()));
    assert_eq!(told(SecretError::Expired), (ErrorCode::Expired, "error.expired".to_owned()));
    assert_eq!(told(SecretError::NotOurs), (ErrorCode::Internal, "error.internal".to_owned()));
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

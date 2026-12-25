use super::{FakeShelf, made_up_token, secret, shown, wait};
use crate::contracts::ingest::Provider;
use crate::secrets::{Held, SecretError};

const NOW: i64 = 1_800_000_000_000;
const TEN_MINUTES: i64 = 600_000;

fn held_token() -> (Held, String) {
    let held = Held::default();
    let check_id = held.hold(Provider::Vercel, secret(&made_up_token()), NOW).unwrap();
    (held, check_id)
}

fn failure(held: &Held, check_id: &str, now_ms: i64) -> SecretError {
    held.take(check_id, now_ms).unwrap_err()
}

#[test]
fn hands_the_token_and_its_provider_over_for_one_successful_save() {
    let (held, check_id) = held_token();
    let taken = held.take(&check_id, NOW + 1).unwrap();
    assert_eq!((taken.provider(), shown(taken.secret().value())), (Provider::Vercel, made_up_token().as_str()));
    taken.saved();
    assert_eq!(failure(&held, &check_id, NOW + 2), SecretError::Saved);
}

#[test]
fn keeps_the_token_when_saving_fails() {
    let (held, check_id) = held_token();
    let shelf = FakeShelf::default();
    shelf.fail_with(|| keyring_core::Error::NoStorageAccess("locked".into()));
    let vault = shelf.vault();
    let save = |now_ms| {
        let taken = held.take(&check_id, now_ms).unwrap();
        wait(vault.save(taken.provider().into(), taken.secret())).inspect(|_| taken.saved())
    };
    assert!(matches!(save(NOW + 1), Err(SecretError::Unavailable(_))));
    shelf.work_again();
    let name = save(NOW + 2).unwrap();
    assert_eq!(shelf.entries()[&name], made_up_token());
}

#[test]
fn a_failed_save_gives_no_new_ten_minutes() {
    let (held, check_id) = held_token();
    drop(held.take(&check_id, NOW + TEN_MINUTES - 1).unwrap());
    assert_eq!(failure(&held, &check_id, NOW + TEN_MINUTES), SecretError::Expired);
}

#[test]
fn nobody_else_gets_the_token_while_it_is_being_saved() {
    let (held, check_id) = held_token();
    let taken = held.take(&check_id, NOW).unwrap();
    assert_eq!(failure(&held, &check_id, NOW), SecretError::BeingSaved);
    drop(taken);
    assert!(held.take(&check_id, NOW).is_ok());
}

#[test]
fn is_over_after_ten_minutes() {
    let (held, check_id) = held_token();
    assert!(held.take(&check_id, NOW + TEN_MINUTES - 1).is_ok());
    assert_eq!(failure(&held, &check_id, NOW + TEN_MINUTES), SecretError::Expired);
    // Once over, it stays over, whatever the clock does.
    assert_eq!(failure(&held, &check_id, NOW), SecretError::Expired);
}

#[test]
fn is_over_when_the_clock_goes_far_back() {
    const FEW_SECONDS: i64 = 5_000;
    let (held, check_id) = held_token();
    assert!(held.take(&check_id, NOW - FEW_SECONDS).is_ok());
    assert_eq!(failure(&held, &check_id, NOW - FEW_SECONDS - 1), SecretError::Expired);
}

#[test]
fn the_token_itself_is_gone_when_the_time_is_over() {
    let (held, _) = held_token();
    assert!(format!("{held:?}").contains("Waiting"));
    held.drop_expired(NOW + TEN_MINUTES);
    let text = format!("{held:?}");
    assert!(!text.contains("Waiting") && text.contains("Expired"), "{text}");
}

#[test]
fn tells_an_unknown_check_from_an_old_one() {
    let (held, check_id) = held_token();
    assert_eq!(failure(&held, "0123", NOW), SecretError::NotFound);
    let other = held.hold(Provider::Supabase, secret(&made_up_token()), NOW).unwrap();
    assert!(check_id != other && check_id.len() == 32);
}

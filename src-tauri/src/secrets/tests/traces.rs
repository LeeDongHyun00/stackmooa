//! A made-up token goes through every function, error and log line. Afterwards nobody finds it anywhere (T2 of 05-security.md).
//!
//! The logger belongs to the whole process, so the way of the token runs in a process of its own: once with
//! the log of the app, once with a logger that writes down everything that any crate says.

use std::fmt::Debug;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use keyring_core::Error;
use log::{LevelFilter, Log, Metadata, Record};
use secrecy::SecretString;

use super::system::{TestVault, alone};
use super::{FakeShelf, jwt, made_up_token, secret, shown, wait};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::AppError;
use crate::secrets::{Held, MAX_UNITS, Secret, SecretError, SecretKind};
use crate::store::Store;
use crate::testing::TempDir;

const FOLDER: &str = "STACKMOOA_TEST_TRACES";
const LOGGER: &str = "STACKMOOA_TEST_LOGGER";
const LOGS: &str = "logs";
const TOLD: &str = "told.txt";
const DONE: &str = "the whole way";

struct Everything(Mutex<fs::File>);

impl Log for Everything {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        writeln!(self.0.lock().unwrap(), "{} {}", record.target(), record.args()).unwrap();
    }

    fn flush(&self) {}
}

/// Every shape in which bytes end up in a file: as text, as UTF-16 and as the list of numbers `Debug` prints.
fn shapes(token: &str) -> Vec<Vec<u8>> {
    let numbers = |bytes: &[u8]| bytes.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ").into_bytes();
    let wide: Vec<u8> = token.encode_utf16().flat_map(u16::to_le_bytes).collect();
    // Printed with {:#?}, every number has a line of its own. Without spaces and line breaks both look the same.
    let dense = |bytes: Vec<u8>| bytes.into_iter().filter(|byte| !byte.is_ascii_whitespace()).collect::<Vec<_>>();
    vec![token.as_bytes().to_vec(), dense(numbers(token.as_bytes())), dense(numbers(&wide)), wide]
}

fn holds_a_trace(content: &[u8], token: &str) -> bool {
    let dense: Vec<u8> = content.iter().copied().filter(|byte| !byte.is_ascii_whitespace()).collect();
    // Half a token is one too many.
    let half = &token[token.len() / 4..token.len() * 3 / 4];
    shapes(half).iter().any(|shape| [content, &dense].iter().any(|place| place.windows(shape.len()).any(|part| part == shape)))
}

fn files_in(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let entries = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    entries.flat_map(|path| if path.is_dir() { files_in(&path) } else { vec![(path.display().to_string(), fs::read(&path).unwrap())] }).collect()
}

fn text_of(files: &[(String, Vec<u8>)], ending: &str) -> String {
    let (_, content) = files.iter().find(|(path, _)| path.ends_with(ending)).unwrap();
    String::from_utf8_lossy(content).into_owned()
}

#[test]
fn the_search_finds_every_shape() {
    let token = made_up_token();
    let wide: Vec<u8> = token.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let error = Error::BadEncoding(token.clone().into_bytes());
    let places = [
        format!("x{token}x").into_bytes(),
        wide.clone(),
        format!("{error:?}").into_bytes(),
        format!("{error:#?}").into_bytes(),
        format!("{wide:?}").into_bytes(),
    ];
    assert!(places.iter().all(|place| holds_a_trace(place, &token)));
    assert!(!holds_a_trace(b"nothing 1, 2, 3", &token));
}

#[test]
fn a_token_leaves_no_trace() {
    if let Ok(folder) = std::env::var(FOLDER) {
        return go_the_whole_way(Path::new(&folder));
    }
    // Also for the processes that are started here.
    let _alone = alone();
    for logger in ["app", "everything"] {
        let dir = TempDir::new();
        let this_test = format!("{}::a_token_leaves_no_trace", module_path!().split_once("::").unwrap().1);
        let output = Command::new(std::env::current_exe().unwrap())
            .args([&this_test, "--exact", "--nocapture"])
            .envs([(FOLDER, dir.path().to_str().unwrap()), (LOGGER, logger)])
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

        let mut files = files_in(dir.path());
        assert!(text_of(&files, TOLD).ends_with(DONE), "the test in the other process didn't run");
        assert!(text_of(&files, ".log").contains("the secure storage can't be used"));
        assert!(names_only_the_start_of_each_entry(&text_of(&files, ".log")));
        assert!(files.iter().any(|(path, _)| path.ends_with(".db")));
        files.extend([("stdout".to_owned(), output.stdout), ("stderr".to_owned(), output.stderr)]);
        for token in tokens() {
            let found: Vec<_> = files.iter().filter(|(_, content)| holds_a_trace(content, &token)).map(|(path, _)| path).collect();
            assert!(found.is_empty(), "{logger}: {found:?}");
        }
    }
}

/// Without this line nobody could ever find an AI key that stayed.
fn names_only_the_start_of_each_entry(log: &str) -> bool {
    let mut told = log.lines().filter_map(|line| line.split_once("the entry of a failed save may still be there, ")).map(|(_, rest)| rest).peekable();
    told.peek().is_some()
        && told.all(|rest| {
            let id = rest.strip_prefix("vercel/").and_then(|rest| rest.split_once('…'));
            id.is_some_and(|(start, rest)| start.len() == 8 && !rest.contains("vercel/") && !rest.contains("StackMooa/"))
        })
}

/// One that is accepted, and one for every reason to refuse.
fn tokens() -> Vec<String> {
    let secret_key = format!("sb_secret_{}", "5f6a7b8c".repeat(4));
    vec![
        made_up_token(),
        secret_key,
        jwt(r#"{"role":"service_role"}"#),
        format!("vcp_{}", "9d8e7f".repeat(MAX_UNITS / 6)),
        format!("vcp_{} x", "1a2b3c4d".repeat(4)),
    ]
}

fn go_the_whole_way(folder: &Path) {
    let logs = folder.join(LOGS);
    if std::env::var(LOGGER).unwrap() == "app" {
        crate::logs::start(&logs);
    } else {
        fs::create_dir_all(&logs).unwrap();
        log::set_boxed_logger(Box::new(Everything(Mutex::new(fs::File::create(logs.join("everything.log")).unwrap())))).unwrap();
        log::set_max_level(LevelFilter::Trace);
    }
    let mut told = String::new();
    refuse(&mut told);
    let name = succeed(&mut told);
    fail(&mut told, &name);
    write_the_row(&folder.join("stackmooa.db"), &name);
    fs::write(folder.join(TOLD), told + DONE).unwrap();
}

fn tell(told: &mut String, what: impl Debug) {
    *told += &format!("{what:?}\n{what:#?}\n");
}

/// As it is logged, printed and sent to the window.
fn tell_error(told: &mut String, error: SecretError) {
    tell(told, &error);
    *told += &format!("{error}\n{}\n", serde_json::to_string(&AppError::from(error.clone())).unwrap());
}

fn refuse(told: &mut String) {
    for token in &tokens()[1..] {
        let refused = Secret::accept(&SecretString::from(token.as_str())).unwrap_err();
        log::error!("{refused} {refused:?}");
        tell(told, refused);
        *told += &refused.to_string();
    }
}

fn succeed(told: &mut String) -> String {
    let test = TestVault::new();
    let held = Held::default();
    let check_id = held.hold(Provider::Supabase, secret(&made_up_token()), 0).unwrap();
    tell(told, &held);
    let taken = held.take(&check_id, 1).unwrap();
    tell(told, &taken);
    tell(told, taken.secret());
    let name = wait(test.vault.save(taken.provider().into(), taken.secret())).unwrap();
    taken.saved();
    let read = wait(test.vault.read(&name)).unwrap();
    assert_eq!(shown(&read), made_up_token());
    tell(told, (&read, &check_id, &name, &test.vault, wait(test.vault.list()).unwrap()));
    tell(told, wait(test.vault.remove_leftovers(Some(Vec::new()))).unwrap());
    tell_error(told, held.take(&check_id, 2).unwrap_err());
    tell_error(told, held.take("unknown", 2).unwrap_err());
    wait(test.vault.remove(&name)).unwrap();
    tell_error(told, wait(test.vault.read(&name)).unwrap_err());
    name
}

/// The errors of the store carry the value itself, as `BadEncoding` really does.
fn fail(told: &mut String, foreign: &str) {
    let shelf = FakeShelf::default();
    let vault = shelf.vault();
    let name = wait(vault.save(SecretKind::Vercel, &secret(&made_up_token()))).unwrap();
    let failures: [fn() -> Error; 4] = [
        || Error::BadEncoding(made_up_token().into_bytes()),
        || Error::BadDataFormat(made_up_token().into_bytes(), made_up_token().into()),
        || Error::Invalid("password".to_owned(), made_up_token()),
        || Error::NoStorageAccess("locked".into()),
    ];
    for failure in failures {
        shelf.fail_with(failure);
        tell_error(told, wait(vault.save(SecretKind::Vercel, &secret(&made_up_token()))).unwrap_err());
        tell_error(told, wait(vault.read(&name)).unwrap_err());
        tell_error(told, wait(vault.remove(&name)).unwrap_err());
        tell_error(told, wait(vault.list()).unwrap_err());
        tell_error(told, wait(vault.remove_leftovers(Some(Vec::new()))).unwrap_err());
    }
    tell_error(told, wait(vault.read(foreign)).unwrap_err());
    tell_error(told, SecretError::Internal("no random numbers"));
}

/// Nothing in this module writes to the database: only the name is handed out, and this is the row it goes into.
/// Whoever writes the real row searches the database again.
fn write_the_row(path: &Path, name: &str) {
    drop(Store::open(path).unwrap());
    let database = rusqlite::Connection::open(path).unwrap();
    let row = "INSERT INTO connection (id, provider, auth_kind, secret_ref, status, created_ms) VALUES ('c1', 'supabase', 'token', ?1, 'ok', 0)";
    assert_eq!(database.execute(row, [name]).unwrap(), 1);
}

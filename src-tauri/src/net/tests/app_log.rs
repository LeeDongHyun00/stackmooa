//! What really gets into the app log, at the level the app has.

use std::cell::RefCell;
use std::sync::Once;

use log::{LevelFilter, Log, Metadata, Record};

use super::*;

thread_local! {
    static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The logger belongs to the whole process, the lines to the thread of the test.
struct ByThread;

impl Log for ByThread {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES.with_borrow_mut(|lines| lines.push(record.args().to_string()));
    }

    fn flush(&self) {}
}

fn logged(run: impl FnOnce()) -> Vec<String> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&ByThread).unwrap();
        log::set_max_level(LevelFilter::Info);
    });
    LINES.take();
    run();
    LINES.take()
}

#[test]
fn a_failed_try_is_logged_with_id_status_reason_and_time_and_nothing_else() {
    let server = Server::answering(403, &format!(r#"{{"message":"{TOKEN}","missing_permissions":["names_stay_out"]}}"#));
    let setup = Setup::online(&server);
    let lines = logged(|| {
        setup.fail(&collector("supabase.project"));
    });
    assert_eq!(lines, ["supabase.project: 403, MissingPermission, 0 ms"]);
    let fine = Server::answering(200, "{}");
    let setup = Setup::online(&fine);
    assert!(logged(|| drop(setup.ask(&collector("supabase.project")).unwrap())).is_empty());
}

#[test]
fn the_last_reason_is_logged_too() {
    let mute = mute();
    let setup = Setup::at(&mute.url, &mute.url, &mute.url);
    let lines = logged(|| {
        setup.fail(&collector("supabase.project"));
    });
    let tried = "supabase.project: no answer (broken), ProviderError, 0 ms";
    assert_eq!(lines, [tried, tried, tried, "supabase.project: NetworkDown after 3 tries"]);
}

#[test]
fn the_log_says_when_nobody_knows_whose_fault_it_is() {
    let mute = mute();
    let mut setup = Setup::at(&mute.url, &mute.url, &mute.url);
    setup.next_run_ms = Some(0);
    let pages = Place { budget: crate::budget::STATUS_PAGES.to_owned(), owner: Owner::App };
    setup.gate.try_pass(&pages, Share::Detail).unwrap();
    let lines = logged(|| {
        setup.fail(&collector("supabase.project"));
    });
    let tried = "supabase.project: no answer (broken), ProviderError, 0 ms";
    assert_eq!(lines, [tried, "supabase.project: ProviderError after 1 tries, and nobody knows whether the internet works"]);
}

#[test]
fn the_log_says_why_there_was_no_connection() {
    // Nobody listens, and the pages answer. Windows takes two seconds to say so.
    let page = Server::answering(200, "");
    let mut setup = Setup::at(&nobody(), &page.url, &page.url);
    setup.next_run_ms = Some(0);
    let lines = logged(|| {
        setup.fail(&collector("supabase.project"));
    });
    assert_eq!(lines, ["supabase.project: no answer (connect), ProviderError, 0 ms"]);
    // No part of a name may be longer than 63 letters, so nobody has to be asked.
    let mut setup = Setup::at(&format!("http://{}.invalid", "x".repeat(64)), &page.url, &page.url);
    setup.next_run_ms = Some(0);
    let lines = logged(|| {
        setup.fail(&collector("supabase.project"));
    });
    assert_eq!(lines, ["supabase.project: no answer (dns), ProviderError, 0 ms"]);
}

//! Is it my internet? The status pages tell a lost connection from a provider that doesn't answer.

use crate::budget::STATUS_PAGES;

use super::*;

fn pages() -> Place {
    Place { budget: STATUS_PAGES.to_owned(), owner: Owner::App }
}

/// Neither the provider nor the pages answer.
fn offline() -> Setup {
    let mute = mute();
    Setup::at(&mute.url, &mute.url, &mute.url)
}

fn fail_page(setup: &Setup, id: &str) -> Failed {
    let collector = collector(id);
    failed(block_on(setup.net.status_pages.get(&setup.call(&collector))))
}

#[test]
fn says_whose_fault_it_is_when_nobody_answers() {
    let page = Server::answering(500, "");
    for (provider, supabase, vercel, reason) in [
        (mute().url, page.url.clone(), mute().url, StatusReason::ProviderError),
        (mute().url, mute().url, page.url.clone(), StatusReason::ProviderError),
        (nobody(), mute().url, mute().url, StatusReason::NetworkDown),
    ] {
        let failed = Setup::at(&provider, &supabase, &vercel).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.status, failed.tries), (reason, None, 3));
    }
    for seen in page.seen() {
        assert_eq!((seen.method.as_str(), authorization(&seen)), ("GET", None));
        assert!(!seen.raw.contains(TOKEN));
    }
}

#[test]
fn a_timeout_stays_a_timeout_when_the_internet_works() {
    let silent = Server::start(|_, _| Reply::Stalls(Vec::new()));
    let (page, mute) = (Server::answering(200, ""), mute());
    for (page, reason) in [(&page.url, StatusReason::Timeout), (&mute.url, StatusReason::NetworkDown)] {
        let mut setup = Setup::at(&silent.url, page, page);
        setup.next_run_ms = Some(0);
        assert_eq!(setup.fail(&hurried()).reason, reason);
    }
}

#[test]
fn an_answer_to_the_last_try_proves_that_the_internet_works() {
    // The number of the only answer, and how often the page is asked. An earlier one may be a minute old.
    for (answered, asked) in [(2, 0), (0, 1)] {
        let server = Server::start(move |number, _| if number == answered { reply(500, &[], b"") } else { Reply::Raw(Vec::new()) });
        let page = Server::answering(200, "");
        let failed = Setup::at(&server.url, &page.url, &page.url).fail(&collector("supabase.projects"));
        assert_eq!((failed.reason, failed.tries), (StatusReason::ProviderError, 3));
        assert_eq!(page.count(), asked, "{answered}");
    }
}

#[test]
fn asks_the_status_pages_once_a_minute_at_most() {
    let page = Server::answering(200, "");
    let mut setup = Setup::at(&mute().url, &page.url, &page.url);
    setup.next_run_ms = Some(0);
    let projects = collector("supabase.projects");
    let ask = |advance_ms| {
        setup.clock.advance(advance_ms);
        assert_eq!(setup.fail(&projects).reason, StatusReason::ProviderError);
        page.count()
    };
    assert_eq!([ask(0), ask(0), ask(59_999), ask(1)], [1, 1, 1, 2]);
}

#[test]
fn claims_nothing_when_the_status_pages_cannot_be_asked() {
    let mut setup = offline();
    setup.next_run_ms = Some(0);
    let projects = collector("supabase.projects");
    // Somebody asked and doesn't say what came of it. One place is left, so only one page can be asked.
    setup.gate.try_pass(&pages(), Share::Detail).unwrap();
    assert_eq!(setup.fail(&projects).reason, StatusReason::ProviderError);
    // Not knowing isn't remembered.
    setup.clock.advance(60_000);
    assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
}

#[test]
fn a_lost_connection_is_never_the_providers_fault_whoever_asks_first() {
    // With all repeats, as in the real app. Two of the three ask the same page.
    let pages = ["status.supabase", "status.supabase_components", "status.vercel"];
    for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [1, 0, 2]] {
        let setup = offline();
        for round in 0..3 {
            for page in order {
                let failed = fail_page(&setup, pages[page]);
                assert_eq!((failed.reason, failed.tries), (StatusReason::NetworkDown, 2), "{order:?} {round}");
                for id in ["supabase.projects", "vercel.projects"] {
                    let failed = setup.fail(&collector(id));
                    assert_eq!((failed.reason, failed.tries), (StatusReason::NetworkDown, 3), "{id} after {}, {order:?} {round}", pages[page]);
                }
            }
        }
    }
}

#[test]
fn a_page_that_is_being_asked_is_waited_for_and_not_asked_again() {
    // Nobody answers, and the requests hang instead of failing at once.
    let hanging = || {
        let (hang_up, wait) = std::sync::mpsc::channel::<()>();
        let wait = std::sync::Mutex::new(wait);
        let server = Server::start(move |_, _| {
            let _ = wait.lock().unwrap().recv();
            Reply::Raw(Vec::new())
        });
        (server, hang_up)
    };
    let until = |server: &Server| {
        while server.count() == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    for id in ["status.supabase", "status.vercel"] {
        let (provider, (supabase, end_supabase), (vercel, end_vercel)) = (mute(), hanging(), hanging());
        let mut setup = Setup::at(&provider.url, &supabase.url, &vercel.url);
        setup.next_run_ms = Some(0);
        let setup = &setup;
        std::thread::scope(|threads| {
            let page = threads.spawn(move || fail_page(setup, id).reason);
            let (its_own, end_its_own, other, end_other) =
                if id == "status.supabase" { (&supabase, end_supabase, &vercel, end_vercel) } else { (&vercel, end_vercel, &supabase, end_supabase) };
            until(its_own);
            let run = threads.spawn(move || setup.fail(&collector("supabase.projects")).reason);
            until(other);
            drop(end_other);
            // The run now knows one page and waits for the other. Too early here only makes the test easier.
            std::thread::sleep(Duration::from_millis(50));
            drop(end_its_own);
            assert_eq!(run.join().unwrap(), StatusReason::NetworkDown, "{id}");
            assert_eq!(page.join().unwrap(), StatusReason::NetworkDown, "{id}");
        });
        assert_eq!((supabase.count(), vercel.count()), (1, 1), "{id}");
    }
}

#[test]
fn a_dropped_request_to_a_page_holds_nobody_up() {
    let page = Server::start(|_, _| {
        std::thread::sleep(Duration::from_secs(2));
        Reply::Raw(Vec::new())
    });
    let mute = mute();
    let mut setup = Setup::at(&mute.url, &page.url, &mute.url);
    setup.next_run_ms = Some(0);
    let status = collector("status.supabase");
    let call = setup.call(&status);
    block_on(async {
        assert!(tokio::time::timeout(Duration::from_millis(100), setup.net.status_pages.get(&call)).await.is_err());
    });
    // One place of the minute is gone with it, so nobody can know.
    assert_eq!(setup.fail(&collector("supabase.projects")).reason, StatusReason::ProviderError);
}

#[test]
fn an_answer_to_an_earlier_try_does_not_hide_a_lost_connection() {
    let first_only = || Server::start(|number, _| if number == 0 { reply(503, &[("retry-after", "60")], b"") } else { Reply::Raw(Vec::new()) });
    let (provider, mute) = (first_only(), mute());
    let failed = Setup::at(&provider.url, &mute.url, &mute.url).fail(&collector("supabase.projects"));
    assert_eq!((failed.reason, failed.tries), (StatusReason::NetworkDown, 3));
    let page = first_only();
    let failed = fail_page(&Setup::at(&mute.url, &page.url, &mute.url), "status.supabase");
    assert_eq!((failed.reason, failed.tries), (StatusReason::NetworkDown, 2));
}

#[test]
fn whoever_asks_at_the_same_time_waits_for_the_same_look() {
    // Slow enough that both are looking at once.
    let slow = || {
        Server::start(|_, _| {
            std::thread::sleep(Duration::from_millis(300));
            Reply::Raw(Vec::new())
        })
    };
    let (provider, supabase, vercel) = (mute(), slow(), slow());
    let mut setup = Setup::at(&provider.url, &supabase.url, &vercel.url);
    setup.next_run_ms = Some(0);
    let setup = Arc::new(setup);
    let runs = [(); 4].map(|()| {
        let setup = Arc::clone(&setup);
        std::thread::spawn(move || setup.fail(&collector("supabase.projects")).reason)
    });
    for run in runs {
        assert_eq!(run.join().unwrap(), StatusReason::NetworkDown);
    }
    assert_eq!((supabase.count(), vercel.count()), (1, 1));
}

#[test]
fn an_older_silence_counts_only_while_the_page_cannot_be_asked_again() {
    let mut setup = offline();
    setup.next_run_ms = Some(0);
    let projects = collector("supabase.projects");
    let fill = || {
        setup.gate.try_pass(&pages(), Share::Look).unwrap();
        setup.gate.try_pass(&pages(), Share::Look).unwrap();
    };
    assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
    setup.clock.advance(119_999);
    fill();
    assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
    setup.clock.advance(1);
    assert_eq!(setup.fail(&projects).reason, StatusReason::ProviderError);
}

#[test]
fn an_answer_from_another_provider_during_the_last_try_is_proof_enough() {
    let setup = Arc::new(std::sync::OnceLock::<Setup>::new());
    // Supabase hangs up, but not before Vercel has answered somebody else.
    let other = Arc::clone(&setup);
    let supabase = Server::start(move |_, _| {
        other.get().unwrap().ask(&collector("vercel.projects")).unwrap();
        Reply::Raw(Vec::new())
    });
    let (vercel, mute) = (Server::answering(200, ""), mute());
    let mut made = Setup::with([&supabase.url, &vercel.url, &mute.url, &mute.url]);
    made.next_run_ms = Some(0);
    let made = setup.get_or_init(|| made);
    assert_eq!(made.fail(&collector("supabase.projects")).reason, StatusReason::ProviderError);
    assert_eq!((vercel.count(), mute.count()), (1, 0), "nobody has to ask the pages");
}

#[test]
fn what_was_known_before_a_sleep_does_not_count_after_it() {
    // On a Mac the monotonic clock stands still meanwhile, so only the wall clock jumps.
    let projects = collector("supabase.projects");
    for hours in [8, -8] {
        let mut setup = offline();
        setup.next_run_ms = Some(0);
        assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
        setup.clock.move_wall(hours * HOUR_MS);
        // The budget still counts the looks from before, so nobody knows.
        assert_eq!(setup.fail(&projects).reason, StatusReason::ProviderError, "{hours}");

        let (page, mute) = (Server::answering(200, ""), mute());
        let mut setup = Setup::at(&mute.url, &page.url, &mute.url);
        setup.next_run_ms = Some(0);
        setup.fail(&projects);
        setup.fail(&projects);
        assert_eq!(page.count(), 1);
        setup.clock.move_wall(hours * HOUR_MS);
        setup.fail(&projects);
        assert_eq!(page.count(), 2, "{hours}: asked again");
    }
}

#[test]
fn an_answer_from_anywhere_ends_the_silence() {
    let server = Server::start(|number, _| if number == 1 { reply(404, &[], b"") } else { Reply::Raw(Vec::new()) });
    let mut setup = Setup::at(&server.url, &mute().url, &mute().url);
    setup.next_run_ms = Some(0);
    let projects = collector("supabase.projects");
    assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
    assert_eq!(setup.fail(&projects).reason, StatusReason::MissingPermission);
    // The budget of the pages is used up, so nobody knows whether it is gone again.
    assert_eq!(setup.fail(&projects).reason, StatusReason::ProviderError);
}

#[test]
fn an_earlier_answer_of_a_provider_does_not_hide_a_lost_connection() {
    let server = Server::start(|number, _| if number == 0 { reply(200, &[], b"") } else { Reply::Raw(Vec::new()) });
    let mut setup = Setup::at(&server.url, &mute().url, &mute().url);
    setup.next_run_ms = Some(0);
    let projects = collector("supabase.projects");
    setup.ask(&projects).unwrap();
    assert_eq!(setup.fail(&projects).reason, StatusReason::NetworkDown);
}

#[test]
fn the_internet_check_agrees_with_the_collector_file() {
    let control = collector("probe.control");
    assert_eq!(control.budget, STATUS_PAGES);
    assert_eq!(Duration::from_secs(u64::from(control.timeout_sec)), internet::TIME);
    assert_eq!(control.auth, CollectorAuth::None);
}

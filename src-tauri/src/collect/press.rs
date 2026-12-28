//! What a person opens and presses about the own service. After a press a new picture is made and shown at once.

use std::collections::BTreeSet;

use tauri::{AppHandle, Manager, Runtime};

use super::picture::{self, Known, RightNow};
use crate::contracts::common::{TargetId, Verdict};
use crate::contracts::ipc::{AppError, FindingRef};
use crate::contracts::screen::{Answer, Finding, FindingStatus, HomeSnapshot, IntentQuestion, QuestionMode, QuestionSubject, TargetDetail};
use crate::home::{self, Feed, JudgeError};
use crate::rules::World;
use crate::state::now_ms;
use crate::store::{IntentAnswers, Judged, Remembered, Store, StoreError, Subject, iso};
use crate::{errors, rules};

pub fn detail<R: Runtime>(app: &AppHandle<R>, store: &Store, service_id: &str, target: &TargetId) -> Result<TargetDetail, AppError> {
    let moment = app.state::<RightNow>().known().moment(now_ms());
    let card = home::open(store, service_id, &rules::in_use()?, moment, &target.0).map_err(told)?.ok_or_else(errors::not_found)?;
    let findings = with_answers(store, service_id, card.findings)?;
    Ok(TargetDetail { findings, ..card })
}

pub fn fold<R: Runtime>(app: &AppHandle<R>, store: &Store, which: &FindingRef, is_folded: bool) -> Result<Finding, AppError> {
    press(app, store, which, |now| write_fold(store, which, is_folded, now))
}

/// `None` takes the answer back.
pub fn answer<R: Runtime>(app: &AppHandle<R>, store: &Store, which: &FindingRef, keys: &[String], answer: Option<Answer>) -> Result<Finding, AppError> {
    press(app, store, which, |now| write_answer(store, which, keys, answer, now))
}

fn press<R: Runtime>(app: &AppHandle<R>, store: &Store, which: &FindingRef, write: impl FnOnce(i64) -> Result<(), AppError>) -> Result<Finding, AppError> {
    let right_now = app.state::<RightNow>();
    let _turn = right_now.turn();
    let Pressed { finding, picture, has_unreadable } = pressed(store, which, right_now.known(), now_ms(), write)?;
    if has_unreadable {
        app.state::<Feed>().note_left_out(&which.service_id);
    }
    if let Some(picture) = picture {
        picture::publish(app, store, &which.service_id, |feed| feed.publish_now(&which.service_id, picture));
    }
    Ok(finding)
}

/// A problem that nobody could look at, or that is folded away because all of it is intended, still asks as it did when it was last
/// written down. The answers since then belong to it too, or nobody could take them back. One that goes on was written down anew, and
/// knows better: an answer no longer counts once the thing got more serious.
pub(super) fn with_answers(store: &Store, service_id: &str, findings: Vec<Finding>) -> Result<Vec<Finding>, StoreError> {
    if findings.iter().all(|finding| finding.question.is_none()) {
        return Ok(findings);
    }
    let Remembered { states, answers, .. } = store.read(|view| view.remembered(service_id))?;
    let goes_on = |finding: &Finding| states.get(&finding.id).is_some_and(|entry| entry.verdict == Verdict::Firing);
    let is_old = |finding: &Finding| finding.status != FindingStatus::Open || !goes_on(finding);
    findings.into_iter().map(|finding| if is_old(&finding) { answered(finding, &answers) } else { Ok(finding) }).collect()
}

fn answered(finding: Finding, answers: &IntentAnswers) -> Result<Finding, StoreError> {
    let (Some(question), Some(set)) = (&finding.question, set_of(&finding)?) else { return Ok(finding) };
    let with_answer = |subject: &QuestionSubject| {
        let given = answers.get(&(set.to_owned(), subject.key.clone()));
        let answered_at = given.map(|given| iso(given.at)).transpose()?;
        Ok(QuestionSubject { answer: given.map(|given| given.answer), answered_at, ..subject.clone() })
    };
    let subjects = question.subjects.iter().map(with_answer).collect::<Result<_, StoreError>>()?;
    Ok(Finding { question: Some(IntentQuestion { subjects, ..question.clone() }), ..finding })
}

/// The list a problem is about.
fn set_of(finding: &Finding) -> Result<Option<&'static str>, StoreError> {
    Ok(rules::all()?.iter().find(|rule| rule.id == finding.rule_id).and_then(home::set_of))
}

struct Pressed {
    finding: Finding,
    picture: Option<HomeSnapshot>,
    /// Some of what was stored could not be read and was left out.
    has_unreadable: bool,
}

/// Writes what was pressed, and gives the problem and the picture as they look after it. Once it is written nothing that fails is told as an
/// error, or the person would think that it doesn't count. Without a picture the next one shows it, within a minute.
fn pressed(store: &Store, which: &FindingRef, known: Known, wall_ms: i64, write: impl FnOnce(i64) -> Result<(), AppError>) -> Result<Pressed, AppError> {
    if store.service()?.is_none_or(|service| service.id != which.service_id) {
        return Err(errors::not_found());
    }
    let stored = store.read(|view| view.remembered(&which.service_id))?;
    let before = found(&stored, which).ok_or_else(errors::not_found)?;
    write(known.moment(wall_ms).now)?;
    let written = as_written(store, which);
    let picture = picture::make(store, &which.service_id, known, wall_ms).inspect_err(|error| log::error!("no picture after a press: {error}")).ok();
    let shown = picture.as_ref().and_then(|judged| judged.home.findings.iter().find(|finding| is_it(finding, which)).cloned());
    // It may be gone from the picture in this very moment, for example behind another one. The press was written all the same.
    let finding = shown.or_else(|| as_written(store, which)).or(written).unwrap_or(before);
    let has_unreadable = !stored.not_understood.is_empty() || picture.as_ref().is_some_and(|judged| !judged.not_understood.is_empty());
    Ok(Pressed { finding, picture: picture.map(|judged| judged.home), has_unreadable })
}

/// The problem as it is written down, with all answers there are
fn as_written(store: &Store, which: &FindingRef) -> Option<Finding> {
    let read = || -> Result<Option<Finding>, StoreError> {
        let before = store.read(|view| view.remembered(&which.service_id))?;
        found(&before, which).map(|finding| answered(finding, &before.answers)).transpose()
    };
    read().unwrap_or_else(|error| {
        log::error!("a problem could not be read after a press: {error}");
        None
    })
}

/// The time tells apart findings that share an id.
fn is_it(finding: &Finding, which: &FindingRef) -> bool {
    finding.id == which.finding_id && finding.started_at == which.opened_at
}

fn found(before: &Remembered, which: &FindingRef) -> Option<Finding> {
    before.states.get(&which.finding_id)?.finding.clone().filter(|finding| is_it(finding, which))
}

fn remembered(store: &Store, which: &FindingRef) -> Result<Finding, AppError> {
    let before = store.read(|view| view.remembered(&which.service_id))?;
    found(&before, which).ok_or_else(errors::not_found)
}

fn write_fold(store: &Store, which: &FindingRef, is_folded: bool, now: i64) -> Result<(), AppError> {
    let (outcome, given_up) = store.judge(&which.service_id, now, |_, before| {
        let (states, outcome) = match found(before, which) {
            None => (None, Err(errors::not_found())),
            Some(finding) => match rules::fold(&before.states, &finding.id, is_folded, now)? {
                None => (None, Err(errors::invalid_input())),
                states => (states, Ok(())),
            },
        };
        let Remembered { states: same, acks, steps, shown, unread, not_understood, .. } = before.clone();
        Ok((Judged { states: states.unwrap_or(same), acks, steps, shown, unread, not_understood }, outcome))
    })?;
    picture::note(&given_up);
    outcome
}

/// One by one, or for a group any number of those that were asked about: the window sends the ones that are left.
fn is_asked(question: &IntentQuestion, keys: &[String]) -> bool {
    let asked: BTreeSet<&String> = question.subjects.iter().map(|subject| &subject.key).collect();
    let answered: BTreeSet<&String> = keys.iter().collect();
    let is_right_number = match question.mode {
        QuestionMode::Each => keys.len() == 1,
        QuestionMode::Group => !keys.is_empty() && answered.len() == keys.len(),
    };
    is_right_number && answered.is_subset(&asked)
}

fn write_answer(store: &Store, which: &FindingRef, keys: &[String], answer: Option<Answer>, now: i64) -> Result<(), AppError> {
    let finding = remembered(store, which)?;
    if finding.question.as_ref().is_none_or(|question| !is_asked(question, keys)) {
        return Err(errors::invalid_input());
    }
    let set = set_of(&finding)?.ok_or_else(errors::not_found)?;
    let Some(answer) = answer else {
        picture::note(&store.take_answers_back(&which.service_id, set, keys, now)?);
        return Ok(());
    };
    let subjects = subjects_of(store, &which.service_id, set, &finding, keys, now)?;
    // It left the list since the picture was made.
    if subjects.len() != keys.len() {
        return Err(errors::not_found());
    }
    picture::note(&store.answer(&which.service_id, &subjects, answer, now)?);
    Ok(())
}

/// The things on the list of the project the problem is about, as serious as they are now.
fn subjects_of(store: &Store, service_id: &str, set: &str, finding: &Finding, keys: &[String], now: i64) -> Result<Vec<Subject>, StoreError> {
    store.read(|view| {
        let world = World::read(view, service_id, now, None)?;
        let places = world.map.groups.iter().map(|group| &group.id.0).chain(world.map.nodes.iter().map(|node| &node.id.0));
        let mut subjects = Vec::new();
        for target in places.filter(|target| world.is_related(target, rules::target_of(finding))) {
            let listed = view.objects(service_id, set, target, now)?.map(|list| list.objects).unwrap_or_default();
            let asked = listed.into_iter().map(|one| one.object).filter(|object| keys.contains(&object.key));
            subjects.extend(asked.map(|object| Subject { set: set.to_owned(), key: object.key, level: object.level }));
        }
        Ok(subjects)
    })
}

fn told(error: JudgeError) -> AppError {
    match error {
        JudgeError::UnknownService => errors::not_found(),
        JudgeError::Store(error) => error.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use serde_json::json;
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tauri::test::mock_app;

    use super::*;
    use crate::contracts::common::ItemId;
    use crate::contracts::demo::{DemoStep, DemoTouched};
    use crate::contracts::ingest::{CoverageUpdate, IngestBatch, IngestItem, IngestSource, ObjectLevel, SourceKind};
    use crate::contracts::ipc::ErrorCode;
    use crate::contracts::rules::Rule;
    use crate::contracts::screen::{CardFact, CardList, CoverageRow, TargetState, Trend};
    use crate::demo::Demo;
    use crate::demo::tests::scenes;
    use crate::rules::Input;
    use crate::store::{Incoming, add_test_service, millis, run_test_sql};
    use crate::testing::TempDir;

    const SERVICE: &str = "service-1";
    const MINUTE: i64 = 60_000;
    const SURE: Known = Known { ahead_ms: 0, is_starting: false };

    /// A step of a demo as if it had been read from the own service. The file of the demo says what the model answers.
    struct Played {
        store: Store,
        step: DemoStep,
        now: i64,
        _dir: TempDir,
    }

    impl Played {
        fn of(scene: &str, last: usize) -> Self {
            let dir = TempDir::new();
            let store = Store::open(&dir.path().join("a.db")).unwrap();
            add_test_service(&store, SERVICE);
            let steps = scenes().into_iter().find(|one| one.id == scene).unwrap().steps;
            // As the model plays them: a judgement every minute, and ten of them before the first step.
            let mut before = millis(&steps[0].as_of).unwrap() - 10 * MINUTE;
            for step in &steps[..=last] {
                let now = millis(&step.as_of).unwrap();
                give(&store, step.ingest.iter().map(|item| with_an_end(item, now)).collect(), now);
                while before < now {
                    before += MINUTE;
                    judged(&store, before);
                }
            }
            let step = steps[last].clone();
            Self { now: millis(&step.as_of).unwrap(), store, step, _dir: dir }
        }

        fn moment(&self) -> home::Moment {
            SURE.moment(self.now)
        }

        fn which(&self, is_it: impl Fn(&Finding) -> bool) -> FindingRef {
            let finding = self.step.expected.findings.iter().find(|one| is_it(one)).unwrap();
            FindingRef { service_id: SERVICE.to_owned(), finding_id: finding.id.clone(), opened_at: finding.started_at.clone() }
        }

        fn fold(&self, which: &FindingRef, is_folded: bool) -> Result<(Finding, HomeSnapshot), AppError> {
            write_fold(&self.store, which, is_folded, self.now).map(|()| self.look(which))
        }

        fn answer(&self, which: &FindingRef, keys: &[&str], answer: Option<Answer>) -> Result<(Finding, HomeSnapshot), AppError> {
            let keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
            write_answer(&self.store, which, &keys, answer, self.now).map(|()| self.look(which))
        }

        fn look(&self, which: &FindingRef) -> (Finding, HomeSnapshot) {
            let picture = judged(&self.store, self.now);
            (picture.findings.iter().find(|finding| is_it(finding, which)).unwrap().clone(), picture)
        }
    }

    /// Judged by every rule there is, as in the demos. The app does not use all of them yet.
    fn judged(store: &Store, now: i64) -> HomeSnapshot {
        let rules = every_rule();
        let judge = store.judge(SERVICE, now, |view, before| {
            let world = World::read(view, SERVICE, now, view.running_since(now)?)?;
            let input = Input { world: &world, rules: &rules, rules_off: &before.rules_off, answers: &before.answers, acks: &before.acks };
            let states = rules::tick(&input, &before.states)?;
            let (picture, judged) = home::look(&input, &states, before, SURE.moment(now), home::ALL_OF_IT)?;
            Ok((judged, picture))
        });
        let picture = judge.unwrap().0;
        HomeSnapshot { findings: with_answers(store, SERVICE, picture.findings).unwrap(), ..picture }
    }

    fn every_rule() -> Vec<&'static Rule> {
        rules::all().unwrap().iter().collect()
    }

    fn with_an_end(item: &IngestItem, now: i64) -> IngestItem {
        match item.clone() {
            IngestItem::Coverage(update) => {
                let stale_after = update.stale_after.or_else(|| iso(now + 24 * 60 * 60_000).ok());
                IngestItem::Coverage(CoverageUpdate { stale_after, ..update })
            }
            other => other,
        }
    }

    fn code<T: std::fmt::Debug>(answer: Result<T, AppError>) -> ErrorCode {
        answer.unwrap_err().code
    }

    fn shown_as<'a>(touched: &'a [DemoTouched], folded: &[String], intended: &[&str]) -> &'a [TargetState] {
        &touched.iter().find(|one| one.folded == folded && one.intended == intended).unwrap().states
    }

    #[test]
    fn an_opened_place_says_what_the_model_says() {
        type Parts<'a> = (&'a [Trend], &'a [CardFact], &'a [CardList], &'a [CoverageRow]);
        for (scene, last) in [("pause-risk", 0), ("open-table", 1), ("open-table", 2)] {
            let played = Played::of(scene, last);
            assert!(!played.step.expected.details.is_empty());
            for told in &played.step.expected.details {
                let card = home::open(&played.store, SERVICE, &every_rule(), played.moment(), &told.target.0).unwrap().unwrap();
                let here: Parts = (&card.trends, &card.facts, &card.lists, &card.coverage);
                assert_eq!(here, (&told.trends[..], &told.facts[..], &told.lists[..], &told.coverage[..]), "{scene} {:?}", told.target);
                assert_eq!((&card.label, &card.notes, &card.console_url), (&told.label, &told.notes, &told.console_url));
                let state = played.step.expected.states.iter().find(|state| state.target == told.target).unwrap();
                assert_eq!(&card.state, state);
                assert_eq!(card.findings.iter().map(|finding| &finding.id).collect::<Vec<_>>(), state.finding_ids.iter().collect::<Vec<_>>());
            }
            assert_eq!(home::open(&played.store, SERVICE, &every_rule(), played.moment(), "nowhere@r9").unwrap(), None);
            assert!(home::open(&played.store, "another", &[], played.moment(), "nowhere@r9").is_err());
        }
    }

    #[test]
    fn what_can_wait_is_folded_away_and_taken_out_again() {
        let played = Played::of("pause-risk", 0);
        let which = played.which(|_| true);
        let (finding, picture) = played.fold(&which, true).unwrap();
        assert_eq!(finding.folded_at, iso(played.now).ok());
        assert_eq!(picture.states, shown_as(&played.step.expected.touched, std::slice::from_ref(&which.finding_id), &[]));
        let (finding, picture) = played.fold(&which, false).unwrap();
        assert_eq!((finding.folded_at, &picture.states), (None, &played.step.expected.states));
        let other_time = FindingRef { opened_at: iso(played.now - 1).unwrap(), ..which.clone() };
        assert_eq!(code(played.fold(&other_time, true)), ErrorCode::NotFound);
        assert_eq!(code(played.answer(&which, &["a"], Some(Answer::Intended))), ErrorCode::InvalidInput, "it asks nothing");
    }

    #[test]
    fn an_answer_changes_the_picture_and_can_be_taken_back() {
        for mode in [QuestionMode::Each, QuestionMode::Group] {
            let is_asked = |finding: &Finding| finding.question.as_ref().is_some_and(|question| question.mode == mode && question.subjects.len() > 1);
            let last = if mode == QuestionMode::Each { 1 } else { 2 };
            let played = Played::of("open-table", last);
            let which = played.which(is_asked);
            let told = played.step.expected.findings.iter().find(|one| one.id == which.finding_id).unwrap();
            let mut keys: Vec<&str> = told.question.as_ref().unwrap().subjects.iter().map(|subject| subject.key.as_str()).collect();
            keys.sort_unstable();
            assert_eq!(code(played.fold(&which, true)), ErrorCode::InvalidInput, "it is answered and not folded");
            assert_eq!(code(played.answer(&which, &[], None)), ErrorCode::InvalidInput);
            assert_eq!(code(played.answer(&which, &["not asked"], None)), ErrorCode::InvalidInput);
            let turns: Vec<&[&str]> = if mode == QuestionMode::Each { keys.chunks(1).collect() } else { vec![&keys[..]] };
            assert_eq!(played.answer(&which, &keys, None).is_err(), mode == QuestionMode::Each, "one by one");
            for turn in &turns {
                let (finding, _) = played.answer(&which, turn, Some(Answer::Intended)).unwrap();
                let subject = finding.question.unwrap().subjects.into_iter().find(|one| one.key == turn[0]).unwrap();
                assert_eq!((subject.answer, subject.answered_at), (Some(Answer::Intended), iso(played.now).ok()));
            }
            let (finding, picture) = played.answer(&which, turns[0], Some(Answer::Intended)).unwrap();
            assert_eq!(finding.status, FindingStatus::Accepted);
            assert_eq!(picture.states, shown_as(&played.step.expected.touched, &[], &keys), "{mode:?}");
            let last = turns.iter().map(|turn| played.answer(&which, turn, None).unwrap().1).last().unwrap();
            assert_eq!(last.states, played.step.expected.states, "{mode:?}");
        }
    }

    #[test]
    fn an_answer_ends_when_the_thing_gets_more_serious_and_can_be_taken_back_when_the_list_is_too_old() {
        let Played { store, step, now, _dir } = Played::of("open-table", 2);
        let is_review = |one: &&Finding| one.rule_id == "sb-3.review";
        let told = step.expected.findings.iter().find(is_review).unwrap();
        let which = FindingRef { service_id: SERVICE.to_owned(), finding_id: told.id.clone(), opened_at: told.started_at.clone() };
        let keys: Vec<String> = told.question.as_ref().unwrap().subjects.iter().map(|subject| subject.key.clone()).collect();
        let answers_in = |finding: &Finding| finding.question.as_ref().unwrap().subjects.iter().map(|subject| subject.answer).collect::<Vec<_>>();
        let opened = |now: i64| {
            let card = home::open(&store, SERVICE, &every_rule(), SURE.moment(now), "data_api@r2").unwrap().unwrap();
            with_answers(&store, SERVICE, card.findings).unwrap().iter().find(is_review).map(answers_in)
        };
        write_answer(&store, &which, &keys[1..], Some(Answer::Intended), now).unwrap();
        judged(&store, now);
        let expected: Vec<_> = std::iter::once(None).chain(vec![Some(Answer::Intended); keys.len() - 1]).collect();
        assert_eq!(opened(now + 1), Some(expected));
        // Answered when it was less serious than it is now
        let lower = Subject { set: "advisor.security".to_owned(), key: keys[1].clone(), level: ObjectLevel::Info };
        store.answer(SERVICE, &[lower], Answer::Intended, now).unwrap();
        judged(&store, now);
        assert_eq!(opened(now + 1).unwrap()[..2], [None, None], "asked again, and the opened place says so too");

        write_answer(&store, &which, &keys, Some(Answer::Intended), now).unwrap();
        judged(&store, now);
        let later = now + 3 * 24 * 60 * MINUTE;
        assert!(write_answer(&store, &which, &keys, Some(Answer::Intended), later).is_err(), "nobody knows how serious they are");
        write_answer(&store, &which, &keys, None, later).unwrap();
        assert!(store.read(|view| view.remembered(SERVICE)).unwrap().answers.is_empty());
    }

    /// The app does not use the rules that ask yet, so the problem closes. A day later it is gone from the picture, and what was pressed counts
    /// all the same.
    #[test]
    fn a_press_that_was_written_is_answered_also_when_the_problem_left_the_picture() {
        let played = Played::of("open-table", 1);
        let which = played.which(|finding| finding.question.is_some());
        let keys = [played.step.expected.findings[0].question.as_ref().unwrap().subjects[0].key.clone()];
        let press = |answer, now| {
            pressed(&played.store, &which, SURE, now, |now| write_answer(&played.store, &which, &keys, answer, now))
                .map(|done| (done.finding, done.picture.unwrap()))
                .unwrap()
        };
        let answers = || played.store.read(|view| view.remembered(SERVICE)).unwrap().answers.len();
        let is_shown = |picture: &HomeSnapshot| picture.findings.iter().any(|one| is_it(one, &which));

        let (finding, picture) = press(Some(Answer::NotIntended), played.now);
        assert!(is_it(&finding, &which) && is_shown(&picture));
        assert_eq!(finding.question.unwrap().subjects[0].answer, Some(Answer::NotIntended));
        assert_eq!(answers(), 1);

        let (finding, picture) = press(None, played.now + 2 * 24 * 60 * MINUTE);
        assert!(is_it(&finding, &which) && !is_shown(&picture));
        assert_eq!(finding.question.unwrap().subjects[0].answer, None);
        assert_eq!(answers(), 0);
    }

    #[test]
    fn a_picture_that_fails_after_a_press_is_no_error() {
        let played = Played::of("pause-risk", 0);
        let which = played.which(|_| true);
        let write = |now| {
            write_fold(&played.store, &which, true, now)?;
            run_test_sql(&played.store, "ALTER TABLE coverage RENAME TO gone");
            Ok(())
        };
        let Pressed { finding, picture, .. } = pressed(&played.store, &which, SURE, played.now, write).unwrap();
        assert_eq!((finding.folded_at, picture), (iso(played.now).ok(), None));
    }

    #[test]
    fn a_press_tells_that_something_stored_could_not_be_read() {
        for (sql, expected) in [("", false), ("UPDATE rule_state SET pending_json = '\"x\"' WHERE rule_id = 'sb-1.service-down'", true)] {
            let played = Played::of("pause-risk", 0);
            let which = played.which(|_| true);
            run_test_sql(&played.store, sql);
            let write = |now| write_fold(&played.store, &which, true, now);
            assert_eq!(pressed(&played.store, &which, SURE, played.now, write).unwrap().has_unreadable, expected, "{sql}");
        }
    }

    #[test]
    fn a_value_that_is_not_read_any_more_is_not_the_current_one() {
        let played = Played::of("pause-risk", 0);
        let current = |now| -> Vec<(String, u32)> {
            let card = home::open(&played.store, SERVICE, &every_rule(), SURE.moment(now), "database@r2").unwrap().unwrap();
            card.trends.into_iter().filter(|trend| trend.current.is_some()).map(|trend| (trend.metric, trend.step_sec)).collect()
        };
        let now: Vec<_> = current(played.now);
        assert!(now.iter().any(|(_, step)| *step < 3600), "{now:?}");
        // The items still count as being read, but the values are three hours old.
        // Only what is read once a day is still the newest there can be.
        let later = current(played.now + 180 * MINUTE);
        assert!(later.iter().all(|(_, step)| *step == 24 * 3600), "{later:?}");
        // The values are new, but nobody could read the items any more.
        run_test_sql(&played.store, "UPDATE coverage SET reading = 'unavailable', reason = 'timeout'");
        assert_eq!(current(played.now), []);
    }

    #[test]
    fn the_problem_as_written_holds_the_answer_before_anybody_judged_again() {
        let played = Played::of("open-table", 1);
        let which = played.which(|finding| finding.question.is_some());
        let key = as_written(&played.store, &which).unwrap().question.unwrap().subjects[0].key.clone();
        write_answer(&played.store, &which, &[key], Some(Answer::Intended), played.now).unwrap();
        let subject = as_written(&played.store, &which).unwrap().question.unwrap().subjects[0].clone();
        assert_eq!((subject.answer, subject.answered_at), (Some(Answer::Intended), iso(played.now).ok()));
    }

    #[test]
    fn an_empty_list_that_was_only_read_in_part_is_not_known() {
        let played = Played::of("pause-risk", 0);
        let place = "database@r2";
        for (is_complete, expected) in [(true, (Some(0), Verdict::Clear)), (false, (None, Verdict::Unavailable))] {
            let now = played.now + if is_complete { MINUTE } else { 2 * MINUTE + 2 * 24 * 60 * MINUTE };
            let list = json!({ "type": "objects", "set": "advisor.security", "target": "supabase@r2", "complete": is_complete, "asOf": iso(now).unwrap(), "objects": [] });
            let read = json!({ "type": "coverage", "itemId": "SB-3", "target": "supabase@r2", "capability": "on", "reading": "ok", "reason": null, "lastSuccessAt": iso(now).unwrap(), "lastAttemptAt": iso(now).unwrap(), "staleAfter": iso(now + 60 * MINUTE).unwrap() });
            give(&played.store, vec![serde_json::from_value(list).unwrap(), serde_json::from_value(read).unwrap()], now);
            let review: Vec<&Rule> = every_rule().into_iter().filter(|rule| rule.id == "sb-3.review").collect();
            let card = home::open(&played.store, SERVICE, &review, SURE.moment(now), place).unwrap().unwrap();
            let groups = card.lists.iter().find(|list| list.set == "advisor.security").unwrap().groups.as_ref().map(Vec::len);
            let verdict = card.coverage.iter().find(|row| row.item_id == ItemId::Sb3).unwrap().verdict;
            assert_eq!((groups, verdict), expected, "read in full: {is_complete}");
        }
    }

    fn give(store: &Store, items: Vec<IngestItem>, now: i64) {
        let source = IngestSource { kind: SourceKind::Live, collector: "test".to_owned() };
        let batch = IngestBatch { schema_version: Default::default(), source, sent_at: iso(now).unwrap(), items };
        store.take_in(Incoming { service_id: SERVICE.to_owned(), batch, progress: None }, now).unwrap();
        store.alive(now).unwrap();
    }

    /// With the rules the app uses now, from the press to the window.
    #[test]
    fn a_press_shows_the_new_picture_at_once() {
        let Played { store, now, _dir, .. } = Played::of("pause-risk", 0);
        let project = "supabase@r2";
        let ends = json!({ "type": "metric", "metric": "token.days_left", "target": project, "start": iso(now).unwrap(), "stepSec": 3600, "values": [0.5], "quality": "measured" });
        give(&store, vec![serde_json::from_value(ends).unwrap()], now);
        let app = mock_app();
        app.manage(Feed::default());
        app.manage(Demo::default());
        app.manage(RightNow::default());
        app.state::<RightNow>().set(Known { ahead_ms: now_ms() - now, is_starting: false });
        let picture = picture::make(&store, SERVICE, app.state::<RightNow>().known(), now_ms()).unwrap().home;
        let finding = picture.findings.iter().find(|finding| finding.rule_id == "a-6.token-expiring").unwrap();
        let which = FindingRef { service_id: SERVICE.to_owned(), finding_id: finding.id.clone(), opened_at: finding.started_at.clone() };

        let card = detail(app.handle(), &store, SERVICE, &TargetId(project.to_owned())).unwrap();
        assert_eq!(card.findings.iter().map(|one| &one.id).collect::<Vec<_>>(), [&which.finding_id]);
        assert_eq!(code(detail(app.handle(), &store, SERVICE, &TargetId("nowhere@r9".to_owned()))), ErrorCode::NotFound);

        assert!(fold(app.handle(), &store, &which, true).unwrap().folded_at.is_some());
        let (sender, pictures) = channel();
        let window = Channel::new(move |body| {
            let InvokeResponseBody::Json(json) = body else { panic!("not JSON") };
            sender.send(json.contains("\"foldedAt\":\"")).ok();
            Ok(())
        });
        app.state::<Feed>().subscribe(SERVICE, window).unwrap();
        assert_eq!(pictures.try_recv(), Ok(true), "it is folded in the picture");
        assert_eq!(fold(app.handle(), &store, &which, false).unwrap().folded_at, None);
        assert_eq!(pictures.try_recv(), Ok(false), "the next one waits for no second");
        assert_eq!(code(answer(app.handle(), &store, &which, &["a".to_owned()], None)), ErrorCode::InvalidInput);
        let other = FindingRef { service_id: "another".to_owned(), ..which };
        assert_eq!(code(fold(app.handle(), &store, &other, true)), ErrorCode::NotFound);
    }
}

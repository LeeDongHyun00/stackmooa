//! What a person said to "is this intended?". It stays on this PC.

use rusqlite::params;

use super::convert::name_of;
use super::full::GivenUp;
use super::{Store, StoreError};
use crate::contracts::ingest::ObjectLevel;
use crate::contracts::screen::Answer;

/// One thing on a list that was asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub set: String,
    pub key: String,
    /// If it rises later the question is asked again.
    pub level: ObjectLevel,
}

impl Store {
    /// All of them or none. Works while the disk is full too.
    pub fn answer(&self, service: &str, subjects: &[Subject], answer: Answer, now: i64) -> Result<Vec<GivenUp>, StoreError> {
        self.write_or_note(now, |connection| {
            let transaction = connection.unchecked_transaction()?;
            for Subject { set, key, level } in subjects {
                transaction
                    .prepare_cached(
                        "INSERT INTO intent_answer (service_id, set_name, object_key, answer, level_then, answered_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                         ON CONFLICT (service_id, set_name, object_key) DO UPDATE
                             SET answer = excluded.answer, level_then = excluded.level_then, answered_ms = excluded.answered_ms",
                    )?
                    .execute(params![service, set, key, name_of(&answer)?, name_of(level)?, now])?;
            }
            transaction.commit()?;
            Ok(())
        })
    }

    /// The question is open again. What was asked about may have left the list since.
    pub fn take_answers_back(&self, service: &str, set: &str, keys: &[String], now: i64) -> Result<Vec<GivenUp>, StoreError> {
        self.write_or_note(now, |connection| {
            let transaction = connection.unchecked_transaction()?;
            for key in keys {
                transaction
                    .prepare_cached("DELETE FROM intent_answer WHERE service_id = ?1 AND set_name = ?2 AND object_key = ?3")?
                    .execute([service, set, key])?;
            }
            transaction.commit()?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::IntentAnswer;
    use crate::store::take_in_tests::{NOON, SERVICE, new_store};
    use crate::store::trouble_tests::make_room;
    use crate::testing::TempDir;

    fn subject(key: &str, level: ObjectLevel) -> Subject {
        Subject { set: "advisor.security".to_owned(), key: key.to_owned(), level }
    }

    #[test]
    fn an_answer_can_be_given_changed_and_taken_back_also_while_the_disk_is_full() {
        for is_full in [false, true] {
            let dir = TempDir::new();
            let store = new_store(&dir).without_waiting_for_the_disk();
            if is_full {
                store.fill_up();
            }
            let known = || store.read(|view| Ok(view.remembered(SERVICE)?.answers)).unwrap();
            let both = [subject("a", ObjectLevel::Error), subject("b", ObjectLevel::Warn)];
            store.answer(SERVICE, &both, Answer::Unsure, NOON).unwrap();
            store.answer(SERVICE, &both[..1], Answer::Intended, NOON + 1).unwrap();
            let key = |name: &str| ("advisor.security".to_owned(), name.to_owned());
            assert_eq!(known()[&key("a")], IntentAnswer { answer: Answer::Intended, level: ObjectLevel::Error, at: NOON + 1 });
            assert_eq!(known()[&key("b")], IntentAnswer { answer: Answer::Unsure, level: ObjectLevel::Warn, at: NOON });
            store.take_answers_back(SERVICE, "advisor.security", &["a".to_owned(), "b".to_owned()], NOON + 2).unwrap();
            assert!(known().is_empty(), "full: {is_full}");
        }
    }

    #[test]
    fn an_answer_given_while_the_disk_was_full_is_still_there_after_a_restart() {
        let dir = TempDir::new();
        let store = new_store(&dir).without_waiting_for_the_disk();
        store.answer(SERVICE, &[subject("old", ObjectLevel::Warn)], Answer::Intended, NOON).unwrap();
        store.fill_up();
        let keys: Vec<String> = (0..200).map(|index| format!("{index}-{}", "k".repeat(100))).collect();
        let many: Vec<Subject> = keys.iter().map(|key| subject(key, ObjectLevel::Error)).collect();
        store.answer(SERVICE, &many, Answer::Intended, NOON + 1).unwrap();
        store.take_answers_back(SERVICE, "advisor.security", &["old".to_owned()], NOON + 2).unwrap();
        assert!(store.waiting_since().is_some(), "it has to wait in memory");

        make_room(&store);
        store.alive(NOON + 60 * 60_000).unwrap();
        assert_eq!(store.waiting_since(), None);
        let path = dir.path().join("stackmooa.db");
        drop(store);
        let answers = Store::open(&path).unwrap().read(|view| Ok(view.remembered(SERVICE)?.answers)).unwrap();
        assert_eq!(answers.len(), 200, "all of them, and the one that was taken back is gone");
        assert!(answers.values().all(|one| *one == IntentAnswer { answer: Answer::Intended, level: ObjectLevel::Error, at: NOON + 1 }));
    }
}

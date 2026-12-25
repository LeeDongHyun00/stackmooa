//! The few lines of a provider's log that are kept beside a finding.

use rusqlite::params;

use super::{Store, StoreError};
use crate::redact::Redacted;

/// One line and the finding it belongs to. Only `redact` can make a `Redacted`, so nothing gets here with its secrets.
#[derive(Debug, Clone, Copy)]
pub struct LogSample<'a> {
    pub service_id: &'a str,
    pub finding_id: &'a str,
    /// When the finding began. It tells apart findings that share an id.
    pub opened_ms: i64,
    pub target_id: &'a str,
    pub at_ms: i64,
    pub line: &'a Redacted,
}

impl Store {
    /// False if the service doesn't exist (any more). While the disk is full the answer is `Full`: a sample is not worth the memory.
    pub fn keep_log_sample(&self, sample: &LogSample<'_>) -> Result<bool, StoreError> {
        let LogSample { service_id, finding_id, opened_ms, target_id, at_ms, line } = *sample;
        self.with(|connection| {
            let kept = connection.execute(
                "INSERT INTO log_sample (service_id, finding_id, opened_ms, target_id, at_ms, line)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6 WHERE EXISTS (SELECT 1 FROM service WHERE id = ?1)",
                params![service_id, finding_id, opened_ms, target_id, at_ms, line.as_str()],
            )?;
            Ok(kept > 0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::{MAX_CHARS, Purpose, redact};
    use crate::store::convert::DAY;
    use crate::store::take_in_tests::{NOON, SERVICE, count, new_store};
    use crate::testing::TempDir;

    fn sample(line: &Redacted) -> LogSample<'_> {
        LogSample { service_id: SERVICE, finding_id: "errors:api", opened_ms: NOON, target_id: "api@r1", at_ms: NOON, line }
    }

    #[test]
    fn a_masked_line_is_kept_for_a_service_that_exists() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let longest = redact(&"가 ".repeat(MAX_CHARS), Purpose::Store, &[]).text;
        for line in [&redact("password=hunter2 failed", Purpose::Store, &[]).text, &longest] {
            assert!(store.keep_log_sample(&sample(line)).unwrap());
            let kept = |connection: &mut rusqlite::Connection| {
                Ok(connection.query_row("SELECT line FROM log_sample ORDER BY id DESC LIMIT 1", [], |row| row.get::<_, String>(0))?)
            };
            let kept = store.with(kept).unwrap();
            assert_eq!(kept, line.as_str());
            assert!(!kept.contains("hunter2"));
        }
        assert!(!store.keep_log_sample(&LogSample { service_id: "nobody", ..sample(&longest) }).unwrap());
        assert_eq!(count(&store, "log_sample"), 2);
        store.remove_service(SERVICE).unwrap();
        assert_eq!(count(&store, "log_sample"), 0);
    }

    #[test]
    fn a_line_goes_after_seven_days() {
        let dir = TempDir::new();
        let store = new_store(&dir);
        let line = redact("failed", Purpose::Store, &[]).text;
        store.keep_log_sample(&sample(&line)).unwrap();
        store.tidy(NOON + 7 * DAY).unwrap();
        assert_eq!(count(&store, "log_sample"), 1);
        store.tidy(NOON + 8 * DAY).unwrap();
        assert_eq!(count(&store, "log_sample"), 0);
    }
}

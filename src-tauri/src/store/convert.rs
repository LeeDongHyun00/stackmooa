//! Between the types of the contract and what the tables hold: times as UTC milliseconds, names as text.

use serde::Serialize;
use serde::de::DeserializeOwned;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::StoreError;
use crate::contracts::common::IsoTime;

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;

/// None if the text is no time.
pub fn millis(time: &IsoTime) -> Option<i64> {
    let parsed = OffsetDateTime::parse(&time.0, &Rfc3339).ok()?;
    i64::try_from(parsed.unix_timestamp_nanos().div_euclid(1_000_000)).ok()
}

pub fn iso(millis: i64) -> Result<IsoTime, StoreError> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
        .ok()
        .and_then(|time| time.format(&Rfc3339).ok())
        .map(IsoTime)
        .ok_or_else(|| unreadable("time"))
}

/// The name an enum has in the contract, for example `deployment.live`.
pub fn name_of<T: Serialize>(value: &T) -> Result<String, StoreError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => Ok(name),
        _ => Err(unreadable("name")),
    }
}

pub fn from_name<T: DeserializeOwned>(name: String) -> Result<T, StoreError> {
    serde_json::from_value(serde_json::Value::String(name)).map_err(|_| unreadable("name"))
}

pub fn json_of<T: Serialize>(value: &T) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|_| unreadable("value"))
}

pub fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, StoreError> {
    serde_json::from_str(text).map_err(|_| unreadable("value"))
}

/// Says what kind of thing it was, never the thing itself: it could hold names of the user's service.
fn unreadable(what: &str) -> StoreError {
    StoreError::Other(format!("a stored {what} can't be converted"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_go_there_and_back() {
        for text in ["2026-12-15T06:00:00Z", "2026-12-15T06:00:00.25Z", "1969-12-31T23:59:59Z"] {
            assert_eq!(iso(millis(&IsoTime(text.to_owned())).unwrap()).unwrap().0, text);
        }
        assert_eq!(millis(&IsoTime("1970-01-02T00:00:00.123Z".to_owned())), Some(DAY + 123));
        assert_eq!(millis(&IsoTime("yesterday".to_owned())), None);
    }
}

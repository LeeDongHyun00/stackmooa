//! Looking into an answer. Whatever is not as expected is another shape, never a zero.

use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{Asked, Unread};

/// The limit in the SQL of the collector files. Exactly as many rows mean that some may be missing.
const MOST_ROWS: usize = 1000;
/// The latest second that is written with ten digits: the year 2286. Larger numbers are finer units.
const LAST_SECOND: f64 = 1e10;

pub fn json(body: &[u8]) -> Result<Value, Unread> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Unread::Shape("json"))?;
    let has = |name: &str| value.get(name).is_some_and(|part| !part.is_null());
    // A log answer has rows and, if something went wrong, a word about it. What else it is called there is not documented.
    let has_error = has("error") || value.get("result").is_some() && (has("errors") || has("message"));
    if has_error { Err(Unread::Error) } else { Ok(value) }
}

/// The place the collector file gives `name`. None if it is missing or null.
pub fn field<'a>(asked: &Asked<'_>, value: &'a Value, name: &str) -> Option<&'a Value> {
    let path = asked.collector.fields.as_ref()?.get(name)?;
    path.split('.').try_fold(value, |value, step| value.get(step)).filter(|value| !value.is_null())
}

pub fn text<'a>(asked: &Asked<'_>, value: &'a Value, name: &'static str) -> Result<&'a str, Unread> {
    field(asked, value, name).and_then(Value::as_str).filter(|text| !text.is_empty()).ok_or(Unread::Shape(name))
}

pub fn flag(asked: &Asked<'_>, value: &Value, name: &'static str) -> Result<bool, Unread> {
    field(asked, value, name).and_then(Value::as_bool).ok_or(Unread::Shape(name))
}

pub fn list<'a>(asked: &Asked<'_>, value: &'a Value, name: &'static str) -> Result<&'a [Value], Unread> {
    field(asked, value, name).and_then(Value::as_array).map(Vec::as_slice).ok_or(Unread::Shape(name))
}

/// The rows of a log question
pub fn log_rows(value: &Value) -> Result<&[Value], Unread> {
    let rows = value.get("result").and_then(Value::as_array).ok_or(Unread::Shape("result"))?;
    if rows.len() >= MOST_ROWS { Err(Unread::Cut) } else { Ok(rows) }
}

/// A finite number that is not negative. The log service may write large counts as text.
pub fn number(value: Option<&Value>) -> Option<f64> {
    let number = match value? {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.parse().ok()?,
        _ => return None,
    };
    (number.is_finite() && number >= 0.0).then_some(number)
}

pub fn column(row: &Value, name: &'static str) -> Result<f64, Unread> {
    number(row.get(name)).ok_or(Unread::Shape(name))
}

/// A time in UTC milliseconds. Supabase writes some without a zone and means UTC.
pub fn moment(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::String(text) => written(text),
        value => {
            let number = number(Some(value))?;
            let unit = [1e3, 1.0, 1e-3].into_iter().zip([LAST_SECOND, LAST_SECOND * 1e3, LAST_SECOND * 1e6]);
            unit.into_iter().find(|(_, last)| number < *last).map(|(factor, _)| whole(number * factor))
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "a time below the year 2286 fits")]
fn whole(number: f64) -> i64 {
    number.floor() as i64
}

fn written(text: &str) -> Option<i64> {
    let (day, clock) = text.trim().split_once(['T', ' '])?;
    let zone = clock.find(['Z', '+', '-']);
    let full = match zone.map(|at| clock.split_at(at)) {
        None => format!("{day}T{clock}Z"),
        // Postgres shortens the zone to the hours.
        Some((clock, zone)) if zone.len() == 3 => format!("{day}T{clock}{zone}:00"),
        Some(_) => format!("{day}T{clock}"),
    };
    let time = OffsetDateTime::parse(&full, &Rfc3339).ok()?;
    i64::try_from(time.unix_timestamp_nanos().div_euclid(1_000_000)).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn times_are_read_in_every_way_supabase_writes_them() {
        let noon = Some(1_797_076_800_000);
        for written in ["2026-12-12T12:00:00", "2026-12-12 12:00:00", "2026-12-12T12:00:00.000Z", "2026-12-12 12:00:00+00", "2026-12-12T21:00:00+09:00"] {
            assert_eq!(moment(Some(&json!(written))), noon, "{written}");
        }
        for number in [json!(1_797_076_800), json!(1_797_076_800_000_i64), json!(1_797_076_800_000_000_i64)] {
            assert_eq!(moment(Some(&number)), noon, "{number}");
        }
        for wrong in [json!("yesterday"), json!(""), json!(null), json!(-5), json!(true), json!("2026-13-40T12:00:00")] {
            assert_eq!(moment(Some(&wrong)), None, "{wrong}");
        }
    }

    #[test]
    fn a_number_can_be_written_as_text_but_never_be_less_than_nothing() {
        assert_eq!([json!(3), json!("3"), json!(3.0)].map(|one| number(Some(&one))), [Some(3.0); 3]);
        assert_eq!([json!(-1), json!("NaN"), json!("inf"), json!(null), json!([])].map(|one| number(Some(&one))), [None; 5]);
    }

    #[test]
    fn an_error_inside_a_success_is_no_empty_list() {
        assert_eq!(json(br#"{"result":[],"error":{"message":"x"}}"#), Err(Unread::Error));
        for other in ["errors", "message"] {
            assert_eq!(json(format!(r#"{{"result":[],"{other}":"x"}}"#).as_bytes()), Err(Unread::Error));
        }
        assert_eq!(json(b""), Err(Unread::Shape("json")));
        assert_eq!(log_rows(&json!({})), Err(Unread::Shape("result")));
        assert!(json(br#"{"result":[],"error":null}"#).is_ok_and(|value| log_rows(&value).is_ok_and(<[Value]>::is_empty)));
        assert_eq!(log_rows(&json!({ "result": vec![1; 1000] })), Err(Unread::Cut));
        assert!(log_rows(&json!({ "result": vec![1; 999] })).is_ok());
    }
}

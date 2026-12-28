//! The log questions that only count

use std::collections::BTreeMap;

use serde_json::Value;

use super::answer::{column, log_rows, moment};
use super::items::{self, Cells};
use super::{Asked, Found, Unread};
use crate::contracts::common::TargetId;
use crate::contracts::ingest::NodeKind;
use crate::store::Labels;

/// The longest name Postgres gives anything, in bytes
const LONGEST_NAME: usize = 63;
/// The error of a value that is there already. Only its message is known to name a constraint.
const NOT_UNIQUE: &str = "23505";
/// More names than that are counted without one.
const MOST_NAMES: usize = 20;

const CONSTRAINT: &str = "constraint";

/// A row and the cell it belongs to
type Placed<'a> = (usize, &'a Value);

/// The rows with the cell they belong to. Some outside the cells that were asked for are left out, but not all.
fn rows_in<'a>(asked: &Asked<'_>, answer: &'a Value) -> Result<(Cells, Vec<Placed<'a>>), Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let mut rows = Vec::new();
    let all = log_rows(answer)?;
    for row in all {
        let at = moment(row.get("minute")).ok_or(Unread::Shape("minute"))?;
        rows.extend(cells.index_of(at).map(|cell| (cell, row)));
    }
    if rows.is_empty() && !all.is_empty() {
        return Err(Unread::Elsewhere);
    }
    Ok((cells, rows))
}

/// A cell without a row had nothing to count: the question was answered.
fn only_count(asked: &Asked<'_>, answer: &Value, target: &TargetId, columns: &[(&'static str, &str)]) -> Result<Found, Unread> {
    let (cells, rows) = rows_in(asked, answer)?;
    let mut found = Vec::new();
    for (name, metric) in columns {
        let mut counts = cells.zeros();
        for (cell, row) in &rows {
            counts[*cell] += column(row, name)?;
        }
        found.extend(items::counts(metric, target.clone(), Labels::new(), cells, &counts)?);
    }
    Ok(Found::of(found))
}

pub fn sign_ins(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let columns = [("login_failures", "auth.login_failures"), ("token_refreshes", "auth.token_refreshes")];
    only_count(asked, answer, &items::target(NodeKind::SupabaseAuth, asked.alias), &columns)
}

pub fn repeats(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    only_count(asked, answer, &items::target(NodeKind::SupabaseDataApi, asked.alias), &[("repeated_groups", "repeat.same_posts")])
}

pub fn boot_errors(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    only_count(asked, answer, &items::target(NodeKind::SupabaseEdgeFunctions, asked.alias), &[("boot_errors", "fn.boot_errors")])
}

/// All errors together, and each kind by itself. The kinds don't overlap, so they can be added up again.
pub fn db_errors(asked: &Asked<'_>, answer: &Value) -> Result<Found, Unread> {
    let (cells, rows) = rows_in(asked, answer)?;
    let mut kinds: BTreeMap<Labels, Vec<f64>> = BTreeMap::new();
    let mut total = cells.zeros();
    for (cell, row) in rows {
        let errors = column(row, "errors")?;
        total[cell] += errors;
        let kind = kind_of(row)?;
        let is_one_more = kinds.len() >= MOST_NAMES && !kinds.contains_key(&kind);
        let kind = if is_one_more { kind.into_iter().filter(|(name, _)| name != CONSTRAINT).collect() } else { kind };
        kinds.entry(kind).or_insert_with(|| cells.zeros())[cell] += errors;
    }
    let target = items::target(NodeKind::SupabaseDatabase, asked.alias);
    let mut found = vec![items::counts("db.errors", target.clone(), Labels::new(), cells, &total)?];
    for (dims, counts) in kinds {
        found.push(items::counts("db.errors", target.clone(), dims, cells, &counts)?);
    }
    Ok(Found::of(found.into_iter().flatten().collect()))
}

fn kind_of(row: &Value) -> Result<Labels, Unread> {
    let text = |name: &'static str| match row.get(name) {
        None | Some(Value::Null) => Ok(""),
        Some(value) => value.as_str().ok_or(Unread::Shape(name)),
    };
    let state = text("sqlstate")?;
    let is_state = state.len() == 5 && state.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    let constraint = text("constraint_name")?;
    let mut dims = items::labels(&[("sqlstate", if is_state { state } else { "unknown" })]);
    if state == NOT_UNIQUE && is_name(constraint) {
        dims.insert(CONSTRAINT.to_owned(), constraint.to_owned());
    }
    Ok(dims)
}

/// An error can repeat what a visitor typed, such as an address. Whatever isn't clearly a name is left out.
fn is_name(text: &str) -> bool {
    (1..=LONGEST_NAME).contains(&text.len()) && text.chars().all(|letter| letter.is_alphanumeric() || letter == '_')
}

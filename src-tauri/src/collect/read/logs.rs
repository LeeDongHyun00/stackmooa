//! The log questions that only count

use std::collections::BTreeMap;

use serde_json::Value;

use super::answer::{column, log_rows, moment};
use super::items::{self, Cells};
use super::{Asked, Found, Unread};
use crate::contracts::common::TargetId;
use crate::contracts::ingest::NodeKind;
use crate::store::Labels;

const LONGEST_NAME: usize = 128;

/// A row and the cell it belongs to
type Placed<'a> = (usize, &'a Value);

/// The rows with the cell they belong to. Rows outside the cells that were asked for are left out.
fn rows_in<'a>(asked: &Asked<'_>, answer: &'a Value) -> Result<(Cells, Vec<Placed<'a>>), Unread> {
    let cells = asked.cells.ok_or(Unread::Shape("cells"))?;
    let mut rows = Vec::new();
    for row in log_rows(answer)? {
        let at = moment(row.get("minute")).ok_or(Unread::Shape("minute"))?;
        rows.extend(cells.index_of(at).map(|cell| (cell, row)));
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
        kinds.entry(kind_of(row)?).or_insert_with(|| cells.zeros())[cell] += errors;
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
    let constraint: String = text("constraint_name")?.chars().filter(|letter| !letter.is_control()).take(LONGEST_NAME).collect();
    let mut dims = items::labels(&[("sqlstate", if is_state { state } else { "unknown" })]);
    if !constraint.is_empty() {
        dims.insert("constraint".to_owned(), constraint);
    }
    Ok(dims)
}

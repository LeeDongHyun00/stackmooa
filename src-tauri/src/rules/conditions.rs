//! Conditions have three answers: true, false, and "not known" (None). What is not known never counts as false.

use std::collections::BTreeMap;

use crate::contracts::ingest::Scalar;
use crate::contracts::rules::{Compare, Condition};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Unknown,
    /// Known to be nothing, for example "there was no deployment".
    Nothing,
    Known(Scalar),
}

impl Value {
    pub const fn number(&self) -> Option<f64> {
        match self {
            Self::Known(Scalar::Number(number)) => Some(*number),
            _ => None,
        }
    }
}

impl From<f64> for Value {
    fn from(number: f64) -> Self {
        Self::Known(Scalar::Number(number))
    }
}

/// A number, or "known to be nothing".
impl From<Option<f64>> for Value {
    fn from(number: Option<f64>) -> Self {
        number.map_or(Self::Nothing, Self::from)
    }
}

pub type Values = BTreeMap<String, Value>;

pub fn evaluate(condition: &Condition, values: &Values) -> Option<bool> {
    match condition {
        Condition::All { all } => settle(all, values, false),
        Condition::Any { any } => settle(any, values, true),
        Condition::Not { not } => evaluate(not, values).map(|inner| !inner),
        Condition::Compare(test) => compare(test, values.get(&test.value).unwrap_or(&Value::Unknown)),
    }
}

/// One part with the answer `decisive` settles it, whatever the others are.
fn settle(parts: &[Condition], values: &Values, decisive: bool) -> Option<bool> {
    let answers: Vec<Option<bool>> = parts.iter().map(|part| evaluate(part, values)).collect();
    if answers.contains(&Some(decisive)) {
        return Some(decisive);
    }
    (!answers.contains(&None)).then_some(!decisive)
}

fn compare(test: &Compare, value: &Value) -> Option<bool> {
    let scalar = match value {
        Value::Unknown => return None,
        Value::Nothing => None,
        Value::Known(scalar) => Some(scalar),
    };
    let holds = |limit: Option<f64>, is_met: fn(f64, f64) -> bool| limit.is_none_or(|limit| value.number().is_some_and(|number| is_met(number, limit)));
    Some(
        holds(test.gte, |number, limit| number >= limit)
            && holds(test.gt, |number, limit| number > limit)
            && holds(test.lte, |number, limit| number <= limit)
            && holds(test.lt, |number, limit| number < limit)
            && test.eq.as_ref().is_none_or(|wanted| wanted.as_ref() == scalar)
            && test.ne.as_ref().is_none_or(|unwanted| unwanted.as_ref() != scalar)
            && test.r#in.as_ref().is_none_or(|all| all.contains(&text_of(scalar))),
    )
}

fn text_of(scalar: Option<&Scalar>) -> String {
    match scalar {
        None => "null".to_owned(),
        Some(Scalar::Bool(value)) => value.to_string(),
        Some(Scalar::Number(value)) => value.to_string(),
        Some(Scalar::Text(value)) => value.clone(),
    }
}

/// The names of the values a condition looks at.
pub fn names_in(condition: &Condition) -> Vec<&str> {
    match condition {
        Condition::All { all: parts } | Condition::Any { any: parts } => parts.iter().flat_map(names_in).collect(),
        Condition::Not { not } => names_in(not),
        Condition::Compare(test) => vec![&test.value],
    }
}

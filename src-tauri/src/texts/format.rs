//! Makes whole sentences out of a key and its values, by the same rules as the window (scripts/stage1/lib/format.ts).
//! `same_as_the_window` below compares the two on every sentence of the demo.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use super::texts_of;
use crate::contracts::common::{IsoTime, Label, Message, MessageParam};
use crate::contracts::ipc::Locale;

type Params = BTreeMap<String, MessageParam>;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const MIB: f64 = 1024.0 * 1024.0;
/// Seconds, Korean, one, many
const UNITS: [(f64, &str, &str, &str); 4] =
    [(86400.0, "일", "day", "days"), (3600.0, "시간", "hour", "hours"), (60.0, "분", "minute", "minutes"), (1.0, "초", "second", "seconds")];

pub struct Speech {
    locale: Locale,
    /// Node and group IDs and their names
    names: HashMap<String, String>,
    offset_at: fn(OffsetDateTime) -> UtcOffset,
}

/// Daylight saving time makes the offset depend on the moment, not only on the place.
fn local_offset_at(moment: OffsetDateTime) -> UtcOffset {
    UtcOffset::local_offset_at(moment).unwrap_or_else(|error| {
        log::warn!("could not read the time zone of this computer, so times are in UTC: {error}");
        UtcOffset::UTC
    })
}

impl Speech {
    pub fn new<'a>(locale: Locale, named: impl IntoIterator<Item = (&'a str, &'a Label)>) -> Self {
        let speech = Self { locale, names: HashMap::new(), offset_at: local_offset_at };
        let names = named.into_iter().map(|(id, label)| (id.to_owned(), speech.name(label))).collect();
        Self { names, ..speech }
    }

    fn name(&self, label: &Label) -> String {
        match label {
            Label::Key { key } => self.say(&Message::new(key)),
            Label::Text { text } => text.clone(),
        }
    }

    pub fn say(&self, message: &Message) -> String {
        let none = Params::new();
        let params = message.params.as_ref().unwrap_or(&none);
        self.fill(self.text(&message.key, params), params)
    }

    /// A sentence of the app's own that has nothing to fill in
    pub fn word(&self, key: &'static str) -> &'static str {
        super::text(self.locale, key)
    }

    pub fn show(&self, param: &MessageParam) -> String {
        let is_ko = self.locale == Locale::Ko;
        match param {
            MessageParam::Text(text) => text.clone(),
            MessageParam::Count(value) => count(*value),
            MessageParam::Percent(value) => format!("{}%", trim(value * 100.0, usize::from(*value < 0.1))),
            MessageParam::Times(value) => format!("{}{}", trim(*value, 1), if is_ko { "배" } else { "×" }),
            MessageParam::Ms(value) if *value >= 1000.0 => format!("{}{}", trim(value / 1000.0, 1), if is_ko { "초" } else { " s" }),
            MessageParam::Ms(value) => format!("{}{}", round(*value), if is_ko { "밀리초" } else { " ms" }),
            MessageParam::Bytes(value) if *value >= GIB => format!("{}GB", trim(value / GIB, 1)),
            MessageParam::Bytes(value) => format!("{}MB", round(value / MIB)),
            MessageParam::Days(value) => amount(value.floor(), is_ko, "일", "day", "days"),
            MessageParam::Duration(value) => duration(*value, is_ko),
            MessageParam::Time(at) => self.time(at),
            MessageParam::Message(message) => self.say(message),
            MessageParam::Node(id) => self.names.get(&id.0).unwrap_or(&id.0).clone(),
            MessageParam::Term(term) => self.text(&format!("term.{term}"), &Params::new()).to_owned(),
        }
    }

    /// A missing key shows itself, so that it is noticed and nothing stops.
    fn text<'a>(&self, key: &'a str, params: &Params) -> &'a str {
        match texts_of(self.locale).get(key) {
            Some(Value::String(text)) => text,
            Some(Value::Object(forms)) => {
                let by = forms.get("by").and_then(Value::as_str).and_then(|name| params.get(name)).and_then(number);
                forms.get(if by == Some(1.0) { "one" } else { "other" }).and_then(Value::as_str).unwrap_or(key)
            }
            _ => key,
        }
    }

    /// Replaces every `{name}`. A name without a value stays as it is.
    fn fill(&self, text: &str, params: &Params) -> String {
        let mut done = String::new();
        let mut rest = text;
        while let Some((before, (name, after))) = rest.split_once('{').and_then(|(before, inside)| Some((before, inside.split_once('}')?))) {
            done.push_str(before);
            match params.get(name) {
                Some(param) => done.push_str(&self.show(param)),
                None => {
                    log::warn!("a sentence has no value for {{{name}}}");
                    done.extend(["{", name, "}"]);
                }
            }
            rest = after;
        }
        done + rest
    }

    fn time(&self, at: &IsoTime) -> String {
        let Ok(moment) = OffsetDateTime::parse(&at.0, &Rfc3339) else { return at.0.clone() };
        let local = moment.to_offset((self.offset_at)(moment));
        let (hour, minute) = ((local.hour() + 11) % 12 + 1, local.minute());
        match (self.locale, local.hour() < 12) {
            (Locale::Ko, true) => format!("오전 {hour}:{minute:02}"),
            (Locale::Ko, false) => format!("오후 {hour}:{minute:02}"),
            (Locale::En, true) => format!("{hour}:{minute:02} AM"),
            (Locale::En, false) => format!("{hour}:{minute:02} PM"),
        }
    }
}

fn number(param: &MessageParam) -> Option<f64> {
    use MessageParam::{Bytes, Count, Days, Duration, Message, Ms, Node, Percent, Term, Text, Time, Times};
    match param {
        Count(value) | Percent(value) | Times(value) | Ms(value) | Bytes(value) | Days(value) | Duration(value) => Some(*value),
        Text(_) | Time(_) | Message(_) | Node(_) | Term(_) => None,
    }
}

/// `toFixed` of JavaScript for 0 or 1 digits. On an exact half it goes up, where Rust goes to the even neighbour (2.5 is "3", not "2").
fn fixed(value: f64, digits: usize) -> String {
    let size = value.abs();
    let is_half = if digits == 0 { size.fract() == 0.5 } else { (size * 4.0).fract() == 0.0 && (size * 2.0).fract() != 0.0 };
    let size = if is_half { size.next_up() } else { size };
    let sign = if value < 0.0 { "-" } else { "" };
    format!("{sign}{size:.digits$}")
}

/// The number without zeros at its end
fn trim(value: f64, digits: usize) -> String {
    let text = fixed(value, digits);
    match text.strip_suffix(".0").unwrap_or(&text) {
        "-0" => "0".to_owned(),
        short => short.to_owned(),
    }
}

/// `Math.round` of JavaScript. A half goes up, also below zero (-2.5 is -2).
fn round(value: f64) -> f64 {
    let rounded = if value.fract() == -0.5 { value.ceil() } else { value.round() };
    // -0 is written as 0.
    rounded + 0.0
}

/// Below 1 with one digit, so that 0.2 requests a minute do not read as 0
fn count(value: f64) -> String {
    let text = trim(value, usize::from(value < 1.0));
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), String::new()), |(whole, rest)| (whole, format!(".{rest}")));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |digits| ("-", digits));
    let is_edge = |index: usize| index > 0 && (digits.len() - index).is_multiple_of(3);
    let grouped: String = digits.char_indices().flat_map(|(index, digit)| is_edge(index).then_some(',').into_iter().chain([digit])).collect();
    format!("{sign}{grouped}{rest}")
}

fn amount(value: f64, is_ko: bool, ko: &str, one: &str, many: &str) -> String {
    if is_ko { format!("{value}{ko}") } else { format!("{value} {}", if value == 1.0 { one } else { many }) }
}

/// The two largest units
fn duration(seconds: f64, is_ko: bool) -> String {
    let Some(first) = UNITS.iter().position(|(size, ..)| seconds >= *size) else { return amount(0.0, is_ko, "초", "second", "seconds") };
    let mut rest = round(seconds);
    let mut parts = Vec::new();
    for (size, ko, one, many) in UNITS.iter().skip(first).take(2) {
        let whole = (rest / size).floor();
        rest -= whole * size;
        if whole > 0.0 {
            parts.push(amount(whole, is_ko, ko, one, many));
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use serde::Deserialize;

    use super::*;

    /// One answer of format.ts
    #[derive(Deserialize)]
    struct Said {
        locale: Locale,
        /// Hours the test's time zone is ahead of UTC
        hours: i8,
        #[serde(default)]
        message: Option<Message>,
        #[serde(default)]
        param: Option<MessageParam>,
        names: BTreeMap<String, Label>,
        text: String,
    }

    #[derive(Deserialize)]
    struct Answers {
        said: Vec<Said>,
        /// Moments and the offset of this computer's own time zone in minutes
        offsets: Vec<(IsoTime, i32)>,
    }

    /// Asks the original, so that there is no copy of its answers that could grow old.
    fn ask_the_window() -> Answers {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/texts/ask-format.ts");
        let output = Command::new("node").arg(script).output().expect("this test needs Node.js, as the window does");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).unwrap()
    }

    #[test]
    fn same_as_the_window() {
        let Answers { said, offsets } = ask_the_window();
        assert!(said.len() > 2000 && said.iter().any(|one| one.param.is_some()), "{}", said.len());
        for one in &said {
            let offset_at: fn(OffsetDateTime) -> UtcOffset = match one.hours {
                0 => |_| UtcOffset::UTC,
                9 => |_| UtcOffset::from_hms(9, 0, 0).unwrap(),
                other => panic!("no offset for {other}"),
            };
            let named = one.names.iter().map(|(id, label)| (id.as_str(), label));
            let speech = Speech { offset_at, ..Speech::new(one.locale, named) };
            let text = one.message.as_ref().map(|message| speech.say(message)).or_else(|| one.param.as_ref().map(|param| speech.show(param)));
            assert_eq!(text.as_ref(), Some(&one.text), "{:?} {:?} {:?}", one.locale, one.message, one.param);
        }
        for (at, minutes) in offsets {
            let moment = OffsetDateTime::parse(&at.0, &Rfc3339).unwrap();
            assert_eq!(i32::from(local_offset_at(moment).whole_minutes()), minutes, "{}", at.0);
        }
    }

    #[test]
    fn a_missing_key_or_value_is_visible_and_stops_nothing() {
        let speech = Speech::new(Locale::En, []);
        assert_eq!(speech.say(&Message::new("nothing.here")), "nothing.here");
        assert_eq!(speech.fill("a {b} c", &Params::new()), "a {b} c");
        assert_eq!(speech.fill("a {b", &Params::new()), "a {b");
    }
}

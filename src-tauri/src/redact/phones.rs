//! Phone numbers. They are personal data like an email address. Other digits are mostly ids, times and versions, so a
//! number has to show by its form or by the name in front of it.

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::tokens::replace_kind;
use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

pub const PHONE: &str = "[전화번호]";

/// So many digits can be a whole number. What follows behind a space is something else.
const WHOLE: usize = 8;
const LONGEST: usize = 15;

/// `+82 10-1234-5678`, `+1 (555) 123-4567`
static INTERNATIONAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(\+|%2B)(\(?[1-9][0-9 ().‐‑–-]{6,40})"));

/// `010-1234-5678`, `(02) 123-4567`, `0171 2345678`, `06 12 34 56 78`, `555-123-4567`, and `01012345678`, the only one
/// that shows without a separator.
static NATIONAL: LazyLock<Regex> = LazyLock::new(|| {
    const GAP: &str = "(?: ?[-‐‑–.] ?| )";
    let forms = [
        format!(r"(82){GAP}\(?0?\)?1[016-9]{GAP}?[0-9]{{3,4}}{GAP}?[0-9]{{4}}"),
        format!(r"(0)10{GAP}?[0-9]{{4}}{GAP}?[0-9]{{4}}"),
        format!(r"(0)[1-9][0-9]{{0,2}}{GAP}[0-9]{{3,4}}{GAP}[0-9]{{4}}"),
        r"(0)[1-9](?:[ .-][0-9]{2}){4}".to_owned(),
        r"(0)[1-9][0-9]{1,2}[ -][0-9]{6,8}".to_owned(),
        format!(r"(\()0[1-9][0-9]{{0,2}}\) ?[0-9]{{3,4}}{GAP}?[0-9]{{4}}"),
        // Without a dash, `200 123 4567` is a status, a time and a size.
        r"(\()[2-9][0-9]{2}\) ?[0-9]{3}[-.][0-9]{4}".to_owned(),
        r"((?:1[-. ])?[2-9])[0-9]{2}[-.][0-9]{3}[-.][0-9]{4}".to_owned(),
    ];
    pattern(&forms.join("|"))
});

/// `"phone":"…"`, `Key (phone)=(…)`, `전화번호는 …`. `phone_confirmed_at` is a time.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    const NAME: &str = r"(?:phone|mobile|(?:\b|_)tel|(?-i:[a-z]Tel)|전화|휴대폰|핸드폰)(?:[ _-]?(?:number|num|no|번호))?";
    const BETWEEN: &str = r#"\\*["'`]?\)?\s*(?:=>|[:=]|%3D|%3A|은|는)?\s*[("'`\\\[]*"#;
    pattern(&format!(r"(?i)({NAME})({BETWEEN})((?:\+|%2B)?\(?[0-9][0-9 ().‐‑–-]{{0,40}})"))
});

static DIGITS: LazyLock<Regex> = LazyLock::new(|| pattern("[0-9]+"));
static DATE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:19|20)[0-9]{2}([-.]?)(?:0[1-9]|1[0-2])[-.]?(?:0[1-9]|[12][0-9]|3[01])(?:[^0-9]|$)"));

pub fn phones(text: &str, counts: &mut Counts) -> String {
    let text = replace_kind(&INTERNATIONAL, text, MaskKind::Phone, counts, |found| mask_international(text, found));
    let text = replace_kind(&NATIONAL, &text, MaskKind::Phone, counts, |found| mask_national(&text, found));
    replace_kind(&NAMED, &text, MaskKind::Phone, counts, |found| mask_named(&text, found))
}

fn mask_international(text: &str, found: &Captures<'_>) -> Option<String> {
    let start = found.get(0)?.start();
    let run = &found[2];
    let digits: String = run.chars().filter(char::is_ascii_digit).collect();
    // `1.2.0+20240501` is a version, and `1e+12345678` a number.
    let before = &text[..start];
    if (before.ends_with(|letter: char| letter.is_ascii_digit()) || ends_with_letter(before)) && !digits.starts_with("82") {
        return None;
    }
    let usual = match digits.as_bytes() {
        [b'8', b'2', b'0', ..] => 13,
        [b'8', b'2', ..] => 12,
        [b'1', ..] => 11,
        _ => LONGEST,
    };
    let number = Number::at_start(run, usual);
    let is_cut = text[found.get(2)?.start() + number.end..].starts_with(|letter: char| letter.is_ascii_digit());
    (!is_cut && (WHOLE..=LONGEST).contains(&number.digits)).then(|| format!("{PHONE}{}", &run[number.end..]))
}

fn mask_national(text: &str, found: &Captures<'_>) -> Option<String> {
    let whole = found.get(0)?;
    let (before, after) = (&text[..whole.start()], &text[whole.end()..]);
    let is_digit = |letter: char| letter.is_ascii_digit();
    let goes_on = after.starts_with(is_digit) || after.strip_prefix(['-', '.']).is_some_and(|rest| rest.starts_with(is_digit));
    // `0.01012345678`
    let is_piece = before.ends_with(is_digit) || before.strip_suffix('.').is_some_and(|rest| rest.ends_with(is_digit));
    let has_letters = after.starts_with(|letter: char| letter.is_ascii_alphabetic()) || ends_with_letter(before);
    let is_bare = whole.as_str().bytes().all(|byte| byte.is_ascii_digit());
    // Groups of four can be the middle of a UUID.
    let first = whole.as_str().bytes().take_while(u8::is_ascii_digit).count();
    let is_id = has_letters && (is_bare || first == 4);
    let has_date = whole.as_str().split(' ').any(|part| DATE.is_match(part));
    (!goes_on && !is_piece && !is_id && !has_date).then(|| PHONE.to_owned())
}

/// The `n` of a line break shown as `\n` doesn't count.
fn ends_with_letter(text: &str) -> bool {
    text.ends_with(|letter: char| letter.is_ascii_alphabetic()) && !text.strip_suffix(['n', 'r', 't']).is_some_and(|rest| rest.ends_with('\\'))
}

fn mask_named(text: &str, found: &Captures<'_>) -> Option<String> {
    const FEWEST: usize = 4;
    const FEWEST_WITHOUT_SIGN: usize = 7;
    const USUAL: usize = 11;
    let (between, run) = (&found[2], &found[3]);
    let word = run.split(' ').next().unwrap_or_default().trim_end_matches(['.', ')']);
    if is_decimal(word) || is_version(word) {
        return None;
    }
    let number = Number::at_start(run, USUAL);
    let has_sign = between.contains([':', '=', '%', '은', '는']);
    // `mobile: 1250ms`
    let has_unit = text[found.get(3)?.start() + number.end..].starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '%');
    let is_phone = number.digits >= if has_sign { FEWEST } else { FEWEST_WITHOUT_SIGN } && !(has_unit && number.digits < WHOLE);
    is_phone.then(|| format!("{}{between}{PHONE}{}", &found[1], &run[number.end..]))
}

/// `0.1234`
fn is_decimal(word: &str) -> bool {
    word.split_once('.').is_some_and(|(whole, rest)| whole.len() < 3 && rest.bytes().all(|byte| byte.is_ascii_digit()))
}

/// `120.0.6099.230`, or an IP address
fn is_version(word: &str) -> bool {
    word.split('.').count() == 4 && word.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
}

struct Number {
    end: usize,
    digits: usize,
}

impl Number {
    /// Takes in one group of digits after the other. `usual` is the length of a whole number, if the country is known.
    fn at_start(run: &str, usual: usize) -> Self {
        let mut number = Self { end: 0, digits: 0 };
        let mut gaps = String::new();
        for group in DIGITS.find_iter(run) {
            let gap = &run[number.end..group.start()];
            // `+82 10-1234-5678 200` and `+821012345678 200`, but `+49 171 234 5678`
            let is_next_word = gap == " " && (gaps.is_empty() || !gaps.trim().is_empty());
            let is_too_long = number.digits + group.len() > usual;
            let is_date = !gap.is_empty() && DATE.is_match(&run[group.start()..]);
            if number.digits >= WHOLE && (is_next_word || is_too_long) || is_date && number.end > 0 {
                break;
            }
            if number.end == 0 && DATE.is_match(&run[group.start()..]) && group.len() == 4 {
                break;
            }
            if number.end > 0 {
                gaps += gap;
            }
            number = Self { end: group.end(), digits: number.digits + group.len() };
        }
        number
    }
}

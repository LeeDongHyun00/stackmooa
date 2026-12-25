//! Secrets that show by the name in front of them: `password: …`, `Authorization: Bearer …`, `Cookie: …`

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::cookies::cookies;
use super::random::is_name;
use super::tokens::{TOKEN, replace};
use super::{Counts, pattern};
use crate::contracts::ipc::MaskKind;

/// `Authorization: Bearer …` in all its spellings, and `Bearer …` alone.
static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    const SCHEME: &str = r#"(?:bearer|basic|token|digest|api-?key|key|jwt|hmac|negotiate)(?:\s+|%20|\+|:\s*)\\*["'`<]?"#;
    const VALUE: &str = "[A-Za-z0-9._~+/=%-]+";
    const OPEN: &str = r#"\\*["'`<]?"#;
    const FIELD: &str = r#"authorization\\*["'`]?\s*[:=]\s*\\*["'`]?"#;
    pattern(&format!(r"(?i)({FIELD}{SCHEME})({VALUE})|({FIELD}|\b(?:bearer|basic)(?:\s+|%20|\+|\s?:\s*){OPEN})({VALUE})"))
});

/// `Authorization: AnyScheme …`. If the first word is a key itself, there is no scheme.
static OTHER_SCHEME: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)(authorization\\*["'`]?\s*[:=]\s*\\*["'`]?)([a-z][a-z0-9-]*)(\s+)([a-z0-9._~+/=%-]+)"#));

/// `PASWORD '…'` is a syntax error, and the log shows the whole statement.
const PASSWORD: &str = "(?:pass?w(?:or|ro)d|passwd|pwd|passphrase|passcode|비밀번호|비번|패스워드|암호)";
/// The same, and short names that only count alone
static FOR_PASSWORDS: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i){PASSWORD}|(?:\b|_)(?:pass|pw)|(?-i:Pass)")));
const NAME: &str = concat!(
    "(?:pass?w(?:or|ro)d|passwd|pwd|passphrase|passcode|비밀번호|비번|패스워드|암호|인증번호|토큰",
    "|secret|token|credentials?|api[_-]?key|(?:access|private|secret|service|role|anon|signing|encryption)[_-]?key",
    "|(?:verification|security|login|one[_-]?time|confirmation|otp|mfa|2fa|auth)[_-]?code",
    r"|(?:\b|_)(?:pass|pw|t?otp|sid|session[_-]?id)|(?-i:[a-z]Pass))s?",
    "(?:_?(?:hash|digest|base|confirmation|confirm|again|new|old|value|plain|raw|[0-9]))?",
);

/// `"password":"…"`, `password: '…'`, `password => "…"` and `PASSWORD '…'`. Escaped quotes don't end the value,
/// and a value without an end goes to the end of the line.
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}\\*["'`]?\]?\s*(?:=>|→|={{1,3}}|:|%3D)\s*|{PASSWORD}\s+E?|\bIDENTIFIED\s+BY\s+)({})"#, quoted())));

/// A name and its value apart: `{"key":"DB_PASSWORD","value":"…"}`. Other fields can stand between them.
static APART: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)(\b{NAMED}(?:{NAME}|cookie)\\*["'`]\s*,[^{{}}]{{0,200}}?\bvalue\\*["'`]?\s*:\s*)({})"#, quoted())));
/// The same with the value in front
static APART_VALUE_FIRST: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)(\bvalue\\*["'`]?\s*:\s*)({})(\s*,[^{{}}]{{0,200}}?\b{NAMED}(?:{NAME}|cookie)\\*["'`])"#, quoted())));
const NAMED: &str = r#"(?:key|name)\\*["'`]?\s*:\s*\\*["'`][^"'`\\]*"#;

/// `["apikey", "…"]`. The next text can also be another name.
static NEIGHBOUR: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)((?:{NAME}|authorization)\\*["'`]\s*,\s*)({})"#, quoted())));

/// Two quotes in SQL stand for one. In `token: 'a, password: 'b'` a quote is missing. What looks like the end is the start of the next value, so both go.
fn quoted() -> String {
    let plain = ['"', '\'', '`'].map(|quote| {
        let doubled = if quote == '\'' { "|''" } else { "" };
        let inside = format!(r"{quote}(?:\\.{doubled}|[^{quote}\\])*");
        format!(r"{inside}[:=]\s*{quote}\w[^{quote}\s]*{quote}(?:\s*:\s*{inside}(?:{quote}|\\?$))?|{inside}(?:{quote}|\\?$)")
    });
    format!(r#"{}|\\+"(?:\\{{2,}}"?|\\[^"\\]|[^"\\])*(?:\\"|"|\\?$)"#, plain.join("|"))
}

/// How Postgres names the values of a key: `Key (email, password)=(…)`.
static IN_KEY: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i)({NAME}[^()=]{{0,80}}\)+=\()(.*?)(\)(?:[^\w)]|$)|$)")));

/// A list or an object behind the name of a secret. A pattern can't find its end, so [`enclosed`] looks for it.
static NESTED: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)(?:{NAME}|cookies?)(\\*)["'`]?\s*(?::|=>?)\s*[\[{{]"#)));
/// `INSERT INTO users (email, password) VALUES (…)`: the values stand in the order of the names, so all of them go.
static INSERTED: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i)\([^()]*{NAME}[^()]*(\\*)\)\s*VALUES\s*\(")));
/// A command of ioredis: `{ name: 'auth', args: [ 'default', '…' ] }`
static REDIS_AUTH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?i)name\\*["'`]?\s*:\s*\\*["'`](?:auth|hello)\\*["'`]\s*,\s*\\*["'`]?args(\\*)["'`]?\s*:\s*\["#));
/// Values without the names of their columns: `params: [ … ]` and `Failing row contains (…)`. Nobody knows which one is a
/// secret. `params: { slug: … }` of Next.js stays.
static UNNAMED: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)(?:\b(?:params|parameters|bindings)(\\*)["'`]?\s*:\s*\[|\bfailing row contains(\\*) \()"#));
/// The same from Postgres (`parameters: $1 = '…'`) and from Drizzle (`Failed query: … params: a,b`)
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(\$[0-9]+ = )('(?:[^']|'')*(?:'|$))"));
static OF_DRIZZLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(\bfailed query:.*?\bparams: ?)([^\s\[{].*?)(\s{2,}at |$)"));

/// `"password":["is too short"]` is an explanation.
static EXPLAINED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)^\[\s*\\*["'`](?:(?:is|must|should|has|can|can't|cannot|needs|required|passwords?|the|at|too|invalid|incorrect|expected|please|minimum|string|does|do|only|use|include|contain)\b[^"'`\\]*|[^"'`\\]*[가-힣] [^"'`\\]*)\\*["'`]\s*\]"#,
    )
});

/// `Password=my dog;Database=x`. Only a name that belongs there ends the password.
static LISTED: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)(\b(?:password|pwd)\s?=\s?)([^;"'\s][^;"']*)({NEXT_IN_LIST})"#)));
const NEXT_IN_LIST: &str =
    r"(?:;\s*(?:server|host|port|database|user|username|uid|(?:command )?timeout|pooling|ssl ?mode|trust server certificate|encrypt)\s?=)";
/// What a mask in such a list looks like to `ASSIGNED`
static LISTED_MASK: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i)^\[토큰\]{NEXT_IN_LIST}$")));

/// `password=…` up to the next space or quote. What is refused comes first and is short, so that no line is read again
/// and again to its end.
static ASSIGNED: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}(?:\]|\[[0-9]*\]|%5D)?(?:=>|={{1,3}}|%3D))(\[토큰\]{NEXT_IN_LIST}|(?:[^\s&"=>]|"\w)(?:[^\s"]|"\w)*)"#)));
/// `&` ends a value only in front of the next name.
static NEXT_PARAMETER: LazyLock<Regex> = LazyLock::new(|| pattern(r"&(?:amp;)?[\w.%\[\]-]+="));
/// `password%22%3A%22…%22`: JSON inside an address
static ENCODED: LazyLock<Regex> = LazyLock::new(|| {
    const NOT_A_QUOTE: &str = r#"(?:[^%\s"&]|%(?:[013-9a-f][0-9a-f]|2[013-9a-f]))+"#;
    pattern(&format!(r"(?i)({NAME}%(?:25)*22%(?:25)*3A(?:%20|\+)?(?:%(?:25)*22)?)({NOT_A_QUOTE})"))
});

/// A number in JSON.
static BARE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}\\*["'`]\s*:\s*)([^\s,}}\]"'`\\\[{{][^\s,}}\]]*)"#)));

/// `password: hunter2` and `password = hunter2`. Here an ordinary sentence can follow too. A list is refused at once, so
/// that no line is read again and again to its end.
static LOOSE: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)({NAME}\]?\s?([:=])\s*)(\[토큰\]|[\[{{]["'`]|[^\s&"'`=>](?:[^\s"'`]|["'`]\w)*)(\s*$)?"#)));

/// `--password hunter`, `-u kim:hunter`
static OPTION: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i)(\s--?(?:[\w-]*{NAME})\s+["'`]?|\s(?:-u|--user)\s+["'`]?[^\s:"'`]+:|\s-p\s?["'`])([^\s"'`-][^\s"'`]*)"#)));

/// A line of `.pgpass`: host, port, database, user, password
static PGPASS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"((?:[\w.-]*[A-Za-z][\w.-]*|\*):(?:[0-9]{2,5}|\*):[A-Za-z*][\w-]*:[A-Za-z*][^\s:]*:)([^\s/][^\s]*)"));

/// `/reset-password/8f3kq9zLm2Pq4Rt6`: whoever has the address can go on.
static ONE_TIME_PATH: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(/(?:reset(?:-password)?|invit(?:e|es|ation|ations)|verify(?:-email)?|confirm(?:-email)?|magic-link|unsubscribe|share)/)([A-Za-z0-9_-]{10,})(\.)?",
    )
});

/// `password is hunter2`, `비밀번호는 hunter2`
static SAID: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r#"(?i)({PASSWORD}(?:는|은|가|이|\s+(?:is|was))\s+)([!-~&&[^"'`(\[]]+)"#)));

/// `인증번호는 482913`, `Your login code is 482913`
static ONE_TIME: LazyLock<Regex> = LazyLock::new(|| {
    const CODE: &str = r"(?:verification|security|login|sign-?in|one-time|confirmation|your) code|(?:\b|_)t?otp(?: code)?|\b[2m]fa code";
    pattern(&format!(r#"(?i)((?:인증 ?(?:번호|코드)|{CODE})(?:는|은|가|이| is|\\*["'`])?\W{{0,4}})([0-9]{{3}}[ -]?[0-9]{{1,5}})\b"#))
});

/// `482913 is your login code`
static ONE_TIME_FIRST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(\b)([0-9]{3}[ -]?[0-9]{1,5})( (?:is|as) (?:your|the) (?:[\w-]+ ){0,4}(?:code|otp|passcode|password|pin)\b)"));

/// `pgp_sym_encrypt(note, 'key')`: text and key both stand between quotes, one of them per round.
static ENCRYPTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"(?i)(\b(?:pgp_\w+|crypt|hmac|digest|encrypt|decrypt)\((?:[^()']|'\[토큰\]')*)({})", quoted())));

/// `code=ab12cd34` at the end of a sign-in. `code=42P01` is an error.
static SIGN_IN_CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(\bcode=)([A-Za-z0-9._~/-]{8,})"));

pub fn named(text: &str, counts: &mut Counts) -> String {
    let text = enclosed(&INSERTED, text, counts, |_| false);
    let text = enclosed(&NESTED, &text, counts, |rest| EXPLAINED.is_match(rest) || AMOUNTS.is_match(rest));
    let text = enclosed(&REDIS_AUTH, &text, counts, |_| false);
    let text = enclosed(&UNNAMED, &text, counts, |_| false);
    let text = replace(&NUMBERED, &text, counts, |found| mask_quoted(found, |_| true));
    let text = replace(&OF_DRIZZLE, &text, counts, mask_second);
    let text = cookies(&text, counts);
    let text = replace(&OTHER_SCHEME, &text, counts, |found| {
        let is_key = !looks_made_up(&found[2]) && looks_made_up(&found[4]);
        is_key.then(|| format!("{}{}{}{TOKEN}", &found[1], &found[2], &found[3]))
    });
    let text = replace(&HEADER, &text, counts, mask_header);
    let text = replace(&APART, &text, counts, |found| mask_quoted(found, |_| true));
    let text = replace(&APART_VALUE_FIRST, &text, counts, |found| mask_quoted(found, |_| true).map(|shown| shown + &found[3]));
    let text = replace(&NEIGHBOUR, &text, counts, |found| mask_quoted(found, |value| looks_made_up(value) && !is_text(value)));
    let text = replace(&QUOTED, &text, counts, |found| {
        if is_unexpected(&text, found) || is_next_name(&text, found) { None } else { mask_quoted(found, |value| !is_nothing(value) && !is_setting(value)) }
    });
    let text = replace(&ENCRYPTED, &text, counts, |found| mask_quoted(found, |_| true));
    let text = replace(&IN_KEY, &text, counts, mask_second);
    let text = replace(&LISTED, &text, counts, mask_second);
    let text = replace(&ASSIGNED, &text, counts, mask_assigned);
    let text = replace(&ENCODED, &text, counts, mask_second);
    let text = replace(&BARE, &text, counts, |found| if is_nothing(&found[2]) || is_amount(&found[1], &found[2]) { None } else { mask_second(found) });
    let text = replace(&PGPASS, &text, counts, mask_second);
    let text = replace(&OPTION, &text, counts, |found| {
        // `-p "8080:80"` is a port.
        let is_port = found[1].trim_matches([' ', '"', '\'', '`']) == "-p" && found[2].bytes().all(|byte| byte.is_ascii_digit() || byte == b':');
        if is_port || is_ordinary(&found[2]) { None } else { mask_second(found) }
    });
    let text = replace(&ONE_TIME_PATH, &text, counts, |found| {
        let has = |test: fn(&char) -> bool| found[2].contains(|letter| test(&letter));
        // `/invite/page-9a2f3c4d.js` is a file.
        let is_code = found.get(3).is_none() && has(char::is_ascii_digit) && has(char::is_ascii_alphabetic);
        is_code.then(|| mask_second(found)).flatten()
    });
    let text = replace(&SAID, &text, counts, |found| looks_made_up(&found[2]).then(|| mask_second(found)).flatten());
    let text = replace(&ONE_TIME, &text, counts, mask_second);
    let text = replace(&ONE_TIME_FIRST, &text, counts, mask_second);
    let text = replace(&SIGN_IN_CODE, &text, counts, |found| {
        let has = |test: fn(&char) -> bool| found[2].contains(|letter| test(&letter));
        (has(char::is_ascii_digit) && has(char::is_ascii_lowercase)).then(|| mask_second(found)).flatten()
    });
    let text = phrases(&text, counts);
    replace(&LOOSE, &text, counts, |found| mask_loose(&text, found))
}

/// `password: correct horse battery`
fn phrases(text: &str, counts: &mut Counts) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(name) = BEFORE_PHRASE.find_at(text, at) {
        let start = name.end();
        at = start;
        if is_function(&text[..name.start()], name.as_str()) {
            continue;
        }
        let mut length = 0;
        let mut words = 0;
        for word in WORD_OF_PHRASE.find_iter(&text[start..]).take(MOST_WORDS) {
            let plain = word.as_str().trim();
            // `user=kim` and `user: kim` begin something new.
            let goes_on = text[start + word.end()..].starts_with(|next: char| !" ,.;)]}\"'`".contains(next));
            if word.start() != length || goes_on || is_ordinary(plain) || is_code_name(plain) {
                break;
            }
            (length, words) = (word.end(), words + 1);
        }
        if words > 1 {
            masked += &text[copied..start];
            masked += TOKEN;
            (copied, at) = (start + length, start + length);
            counts.add(MaskKind::Token);
        }
    }
    masked + &text[copied..]
}

static BEFORE_PHRASE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?i){PASSWORD}(?:\s?:\s*|\s=\s)")));
static WORD_OF_PHRASE: LazyLock<Regex> = LazyLock::new(|| pattern(r" ?\p{L}+"));
const MOST_WORDS: usize = 24;

/// `"tokens":{"input":1500,"output":20}` of a language model
static AMOUNTS: LazyLock<Regex> = LazyLock::new(|| pattern(r#"^\{(?:\s*\\*["'`]?\w+\\*["'`]?\s*:\s*[0-9.]+\s*,?)+\s*\}"#));

/// `max_tokens=4096` and `secrets: 3`
fn is_amount(name: &str, value: &str) -> bool {
    let name = name.trim_end_matches(|letter: char| !letter.is_alphanumeric()).to_ascii_lowercase();
    let is_many = ["tokens", "secrets", "keys"].iter().any(|end| name.ends_with(end));
    is_many && value.trim_end_matches([',', ';', '.', ')']).bytes().all(|byte| byte.is_ascii_digit() || b".,".contains(&byte))
}

/// Masks a whole list or object, however deep it goes.
fn enclosed(names: &Regex, text: &str, counts: &mut Counts, is_harmless: impl Fn(&str) -> bool) -> String {
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(found) = names.captures_at(text, at) {
        let Some(whole) = found.get(0) else { break };
        let slashes = found.get(1).map_or("", |slashes| slashes.as_str());
        let start = whole.end() - 1;
        if is_unexpected(text, &found) || text[..whole.start()].ends_with("weak_") || is_harmless(&text[start..]) {
            at = whole.end();
            continue;
        }
        at = start + end_of_value(&text[start..], slashes.len());
        if text[start..].starts_with('(') {
            at = end_of_rows(text, at, slashes.len());
        }
        if !matches!(&text[start..at], TOKEN | "([토큰])") {
            masked += &text[copied..start];
            masked += if text[start..].starts_with('(') { "([토큰])" } else { TOKEN };
            copied = at;
            counts.add(MaskKind::Token);
        }
    }
    masked + &text[copied..]
}

/// `VALUES (…), (…)`
fn end_of_rows(text: &str, mut end: usize, slashes: usize) -> usize {
    while let Some(next) = text[end..].trim_start().strip_prefix(',').map(str::trim_start).filter(|next| next.starts_with('(')) {
        end = text.len() - next.len() + end_of_value(next, slashes);
    }
    end
}

/// Where the bracket at the start is closed again, or the end of the text. In JSON inside JSON a quote has `slashes`
/// in front of it (1, 3, 7 …); with more of them it belongs to the text between the quotes.
fn end_of_value(text: &str, slashes: usize) -> usize {
    let (mut depth, mut open_quote, mut slashes_before) = (0_usize, None, 0);
    for (at, letter) in text.char_indices() {
        let is_edge = slashes_before % (2 * (slashes + 1)) == slashes;
        slashes_before = if letter == '\\' { slashes_before + 1 } else { 0 };
        match (letter, open_quote) {
            ('"' | '\'' | '`', None) => open_quote = Some(letter),
            (_, Some(quote)) if letter == quote && is_edge => open_quote = None,
            ('[' | '{' | '(', None) => depth += 1,
            (']' | '}' | ')', None) => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return at + letter.len_utf8();
        }
    }
    text.len()
}

fn mask_second(found: &Captures<'_>) -> Option<String> {
    let value = &found[2];
    let rest = found.get(3).map_or("", |rest| rest.as_str());
    (!value.is_empty() && value != TOKEN).then(|| format!("{}{TOKEN}{rest}", &found[1]))
}

fn mask_assigned(found: &Captures<'_>) -> Option<String> {
    let end = NEXT_PARAMETER.find(&found[2]).map_or(found[2].len(), |next| next.start());
    let (value, rest) = found[2].split_at(end);
    let is_harmless =
        value.is_empty() || value == TOKEN || is_nothing(value) || is_code(value) || is_amount(&found[1], &found[2]) || LISTED_MASK.is_match(value);
    (!is_harmless).then(|| format!("{}{TOKEN}{rest}", &found[1]))
}

/// The text between the quotes, if `is_secret` says so. The quotes stay.
fn mask_quoted(found: &Captures<'_>, is_secret: impl Fn(&str) -> bool) -> Option<String> {
    let quoted = &found[2];
    let start = quoted.find(['"', '\'', '`'])? + 1;
    let quote = &quoted[..start];
    let (value, end) = quoted[start..].strip_suffix(quote).map_or((&quoted[start..], ""), |value| (value, quote));
    (!value.is_empty() && value != TOKEN && is_secret(value)).then(|| format!("{}{quote}{TOKEN}{end}", &found[1]))
}

fn mask_header(found: &Captures<'_>) -> Option<String> {
    const LONG_WORD: usize = 10;
    const FIELD: &str = "authorization";
    if let (Some(before), Some(value)) = (found.get(1), found.get(2)) {
        return (!is_ordinary(value.as_str())).then(|| format!("{}{TOKEN}", before.as_str()));
    }
    let (before, value) = (&found[3], &found[4]);
    // `Bearer realm="…"` is the answer of a server.
    let is_answer = value.len() < ENDLESS && ["realm=", "error=", "scope=", "charset="].iter().any(|name| value.starts_with(name));
    let is_long = before.starts_with("Bearer") && value.len() >= LONG_WORD && !is_ordinary(value);
    let is_header = before.get(..FIELD.len()).is_some_and(|start| start.eq_ignore_ascii_case(FIELD));
    (!is_answer && (looks_made_up(value) || is_long || is_header && is_joined(value, 2))).then(|| format!("{before}{TOKEN}"))
}

fn mask_loose(text: &str, found: &Captures<'_>) -> Option<String> {
    const SHORTEST: usize = 4;
    let (name, value) = (&found[1], found[3].trim_end_matches([',', ';', '.', ')', '}', ']']));
    // [`enclosed`] has looked at it already.
    let is_list = value.starts_with(['[', '{']) && value.contains(['"', '\'', '`']);
    if value.is_empty()
        || is_list
        || found[3].starts_with(TOKEN)
        || is_nothing(value)
        || is_ordinary(value)
        || is_code(value)
        || is_code_name(value)
        || is_amount(&found[1], value)
        || ERROR_CODE.is_match(value)
    {
        return None;
    }
    let is_label = found.get(0).is_some_and(|whole| is_function(&text[..whole.start()], name));
    let is_whole_rest = &found[2] == "=" && (found.get(4).is_some() || found[3].ends_with([',', ';']));
    let is_password = !is_label && is_for_passwords(name) && (value.chars().count() >= SHORTEST || &found[2] == "=");
    let is_setting = &found[2] == ":" && is_environment(&text[..found.get(0).map_or(0, |whole| whole.start())], name, value);
    let is_secret = is_whole_rest
        || is_password
        || looks_made_up(value)
        || is_setting
        || &found[2] == ":" && !is_label && (is_joined(value, 3) || !is_for_tokens(name) && is_joined(&value.replace('_', "-"), 3));
    is_secret.then(|| format!("{name}{TOKEN}{}{}", &found[3][value.len()..], found.get(4).map_or("", |end| end.as_str())))
}

const VERBS: [&str; 24] = [
    "reset", "forgot", "update", "change", "verify", "validate", "check", "compare", "hash", "refresh", "get", "set", "create", "generate", "sign", "send",
    "handle", "on", "use", "fetch", "find", "delete", "revoke", "exchange",
];

/// `resetPassword: …` and `handleResetPassword: …` say which function writes the line.
fn is_function(before: &str, name: &str) -> bool {
    let start = before.rfind(|letter: char| !letter.is_ascii_alphanumeric()).map_or(0, |at| at + 1);
    // The letter in front can be Korean.
    let word = before.get(start..).unwrap_or_default();
    name.starts_with(|letter: char| letter.is_ascii_uppercase()) && VERBS.iter().any(|verb| word.starts_with(verb))
}

/// Codes of PostgREST and Prisma
static ERROR_CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:PGRST[0-9]{3}|P[0-9]{4}):?$"));

/// `TokenExpiredError` and `getSigningKey`
fn is_code_name(value: &str) -> bool {
    let word = value.trim_end_matches(':');
    let is_verb = |verb: &&str| word.strip_prefix(*verb).is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_uppercase()));
    let is_plain = word.bytes().all(|letter| letter.is_ascii_alphabetic()) && is_name(word);
    is_plain && (word.ends_with("Error") || word.ends_with("Exception") || VERBS.iter().any(is_verb))
}

/// Words of a message about a secret
const FAILURES: [&str; 27] = [
    "bad",
    "denied",
    "empty",
    "exceeded",
    "err",
    "error",
    "expired",
    "failed",
    "false",
    "found",
    "incorrect",
    "invalid",
    "malformed",
    "mismatch",
    "missing",
    "no",
    "not",
    "null",
    "refused",
    "rejected",
    "required",
    "revoked",
    "unauthorized",
    "undefined",
    "unexpected",
    "unknown",
    "unsupported",
];

/// Looks at one word and its parts. In `my-secret-key<failed` the message begins behind it.
fn has_failure(words: &str) -> bool {
    let word = words.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-' && letter != '_').next().unwrap_or_default();
    word.split(|letter: char| !letter.is_ascii_alphanumeric()).any(|word| FAILURES.iter().any(|failure| word.eq_ignore_ascii_case(failure)))
}

/// `my-super-secret-key`. `not-found-here` and `refresh_token_not_found` are messages.
fn is_joined(value: &str, fewest_words: usize) -> bool {
    value.len() < ENDLESS && value.split('-').filter(|word| !word.is_empty()).count() >= fewest_words && !has_failure(value)
}

/// `refresh_token_not_found` and `access_token` stand behind `token:` in messages.
fn is_for_tokens(name: &str) -> bool {
    name.to_ascii_lowercase().contains("token")
}

/// Behind `JWT_SECRET:` and `x-api-key:` stands the secret itself. `INVALID_TOKEN: …` is the name of an error, and
/// `API_KEY: present` says only that there is one.
fn is_environment(before: &str, name: &str, value: &str) -> bool {
    const STATES: [&str; 12] = ["available", "changed", "configured", "defined", "exists", "found", "loaded", "present", "set", "unset", "used", "yes"];
    let start = before.rfind(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_' && letter != '-').map_or(0, |at| at + 1);
    let prefix = before.get(start..).unwrap_or_default();
    let has_small = |text: &str| text.contains(|letter: char| letter.is_ascii_lowercase());
    let is_setting = !has_small(prefix) && !has_small(name) && (prefix.ends_with('_') || name.trim_end().contains('_'));
    let is_header = prefix.eq_ignore_ascii_case("x-");
    let is_state = STATES.iter().any(|state| value.eq_ignore_ascii_case(state));
    (is_setting || is_header) && !is_state && !has_failure(prefix) && !has_failure(value)
}

/// Behind these even an ordinary word is likely to be the secret itself.
fn is_for_passwords(name: &str) -> bool {
    FOR_PASSWORDS.is_match(name)
}

/// `Unexpected token: {` is about a letter in a program.
fn is_unexpected(text: &str, found: &Captures<'_>) -> bool {
    const WORD: &str = "unexpected";
    let before = found.get(0).map_or("", |whole| &text[..whole.start()]).trim_end();
    before.len().checked_sub(WORD.len()).and_then(|start| before.get(start..)).is_some_and(|end| end.eq_ignore_ascii_case(WORD))
}

/// In `token: "ref":"…"` the first value is missing, and `ref` is a name again.
fn is_next_name(text: &str, found: &Captures<'_>) -> bool {
    let behind = found.get(0).map_or("", |whole| &text[whole.end()..]);
    let next = behind.trim_start().strip_prefix(':').map(str::trim_start);
    let is_word = found[2].trim_matches(['"', '\'', '`', '\\']).bytes().all(|letter| letter.is_ascii_alphabetic() || letter == b'_');
    is_word && next.is_some_and(|next| next.starts_with(['"', '\'', '`', '\\']))
}

/// There was no secret, and that may be the whole mistake.
fn is_nothing(value: &str) -> bool {
    let value = value.trim_end_matches([',', ';', '.', ')', '}', ']']);
    ["null", "undefined", "none", "nil", "nan", "true", "false"].iter().any(|word| value.eq_ignore_ascii_case(word))
}

/// Settings of `fetch` and express-session
fn is_setting(value: &str) -> bool {
    ["include", "omit", "same-origin", "connect.sid"].contains(&value)
}

/// The words an error goes on with: `password: must be longer`, `Authorization: token expired`
fn is_ordinary(value: &str) -> bool {
    const WORDS: &str = " a an and are as at authentication authorization be bigint but by can cannot char characters check could denied did do does \
        empty error exceeded expected expired expires failed failure for format from given got had has have header if in incorrect integer invalid is it \
        issued its length less login long malformed may mismatch missing more must needs new no not number of ok on only optional or password permission \
        please provided received refresh refused rejected required reset revoked role scheme should short signature some string text than that the they \
        this to token tokens too type unauthorized unknown unsupported use user validation value varchar verification was weak when which will with \
        without wrong you your ";
    let value = value.trim_end_matches([',', ';', '.', ')', '}', ']', ':', '!']).to_ascii_lowercase();
    // `비밀번호: 8자 이상이어야 해요`, but not `사랑해1234`
    let after_number = value.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let is_korean = !after_number.is_empty() && after_number.chars().all(|letter| !letter.is_ascii() && letter.is_alphabetic());
    is_korean || is_nothing(&value) || !value.is_empty() && WORDS.contains(&format!(" {value} "))
}

/// `$1`, `?`, `crypt(…)`, `NEW.password` and `process.env.DB_PASSWORD` say where the secret comes from, not what it is.
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    const PLACE: &str = r"(?i:process|new|old|excluded|req|request|env|body|this|import|deno)(?:\.[A-Za-z_]\w*)+";
    const CALL: &str = r"[A-Za-z_][A-Za-z_.]*\((?:[A-Za-z_$][\w.$,]*)?";
    pattern(&format!(r"^(?:\$[0-9]+|\?|{PLACE}|{CALL})[),;]*$"))
});

/// `Summer(2024)!x` and `this.Zebra99x` are passwords.
fn is_code(value: &str) -> bool {
    value.len() < ENDLESS && CODE.is_match(value) && value.split(|letter: char| !letter.is_ascii_alphanumeric()).all(is_name)
}

/// Nobody writes a name or a word as long as this.
const ENDLESS: usize = 80;

/// Several words with spaces between them
fn is_text(value: &str) -> bool {
    value.contains(' ')
}

/// "Bearer of bad news", "basic JavaScript" and "Token: expired" are ordinary words. A key has digits, signs,
/// capitals all over or no end.
fn looks_made_up(value: &str) -> bool {
    const SHORTEST: usize = 6;
    const CAPITALS: usize = 2;
    const NO_END: usize = 20;
    let has_sign = value.contains(['~', '+', '=', '%', '!', '@', '#', '$', '^', '*']);
    let has_digit = value.contains(|letter: char| letter.is_ascii_digit());
    let capitals = value.as_bytes().windows(2).filter(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase()).count();
    let is_call = value.contains(['(', '[']);
    value.len() >= ENDLESS
        || value.len() >= SHORTEST && (has_digit || has_sign || capitals >= CAPITALS && !is_call)
        || value.len() >= NO_END && !value.contains(['_', '-', '.', '(', '['])
}

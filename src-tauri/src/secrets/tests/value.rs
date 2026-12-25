use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use super::{accept, jwt, made_up_token, secret, shown};
use crate::secrets::{MAX_UNITS, Refused};

#[test]
fn takes_the_tokens_of_both_providers() {
    let long = "0a1b2c3d4e".repeat(4);
    for token in [format!("sbp_{long}"), format!("vcp_{long}"), "aB3".repeat(8), jwt(r#"{"role":"anon"}"#), format!("sb_publishable_{long}")] {
        assert_eq!(shown(secret(&token).value()), token);
    }
}

#[test]
fn takes_away_what_was_copied_along() {
    let token = made_up_token();
    let pasted = [
        format!("  {token}\r\n"),
        format!("\"{token}\""),
        format!("'{token}'"),
        format!("“{token}”"),
        format!("\u{feff}{token}\u{200b}"),
        format!("Bearer {token}"),
        format!("bearer\t{token}\n"),
        format!(" \"Bearer '{token}'\" "),
    ];
    for text in pasted {
        assert_eq!(shown(secret(&text).value()), token, "{text:?}");
    }
}

#[test]
fn keeps_a_token_that_only_starts_like_the_word_bearer() {
    assert_eq!(shown(secret("bearer0123456789").value()), "bearer0123456789");
}

#[test]
fn refuses_nothing() {
    for text in ["", "  \n", "\"\"", "Bearer ", "Bearer", "'Bearer '"] {
        assert_eq!(accept(text).unwrap_err(), Refused::Empty, "{text:?}");
    }
}

#[test]
fn refuses_the_keys_that_open_everything() {
    let secret_key = format!("sb_secret_{}", "0a1b".repeat(6));
    for text in [secret_key.clone(), format!(" \"{secret_key}\""), format!("Bearer {secret_key}"), format!("SUPABASE_KEY={secret_key}")] {
        assert_eq!(accept(&text).unwrap_err(), Refused::SecretKey, "{text}");
    }
    let service_role = jwt(r#"{"iss":"supabase","role":"service_role","iat":1700000000}"#);
    for text in [service_role.clone(), format!("Bearer {service_role}\n"), format!("KEY={service_role}"), jwt(r#"{"role":"service\u005frole"}"#)] {
        assert_eq!(accept(&text).unwrap_err(), Refused::ServiceRole, "{text}");
    }
}

#[test]
fn reads_the_role_however_the_middle_part_is_written() {
    // Each length leaves another number of `=` at the end, and `~~~???` gives the letters `+` and `/`.
    for filling in ["", "a", "ab", "~~~???"] {
        let middle = BASE64_STANDARD.encode(format!(r#"{{"x":"{filling}","role":"service_role"}}"#));
        assert_eq!(accept(&format!("eyJhbGciOiJIUzI1NiJ9.{middle}.c2ln")).unwrap_err(), Refused::ServiceRole, "{middle}");
    }
}

#[test]
fn only_the_role_itself_counts() {
    let harmless = jwt(r#"{"role":"authenticated","note":"service_role"}"#);
    assert_eq!(shown(secret(&harmless).value()), harmless);
}

#[test]
fn refuses_a_value_that_is_too_long_instead_of_cutting_it() {
    assert_eq!(shown(secret(&"a".repeat(MAX_UNITS)).value()).len(), MAX_UNITS);
    assert_eq!(accept(&"a".repeat(MAX_UNITS + 1)).unwrap_err(), Refused::TooLong);
    // The limit counts what is kept, not what came along.
    assert!(accept(&format!("  {}  ", "a".repeat(MAX_UNITS))).is_ok());
}

/// A `service_role` key with a line break in the middle can't be read as one. It must not slip through.
#[test]
fn refuses_what_is_not_one_word() {
    let key = jwt(r#"{"role":"service_role"}"#);
    let (start, end) = key.split_at(key.len() / 2);
    for text in [format!("{start}\n{end}"), format!("{start}\u{200b}{end}"), "two words".to_owned(), "키".to_owned(), "a\0b".to_owned()] {
        assert_eq!(accept(&text).unwrap_err(), Refused::NotAKey, "{text:?}");
    }
}

#[test]
fn never_shows_the_value() {
    let token = made_up_token();
    let text = format!("{:?} {:#?}", secret(&token), secret(&token).value());
    assert!(!text.contains("0a1b"), "{text}");
}

/// A paste may be as long as it wants.
#[test]
fn takes_any_number_of_schemes_away() {
    let pasted = format!("{}{}", "Bearer ".repeat(100_000), made_up_token());
    assert_eq!(shown(secret(&pasted).value()), made_up_token());
}

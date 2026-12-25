use std::fmt;

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use secrecy::zeroize::Zeroizing;
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;

/// Windows keeps 2,560 bytes per entry and stores UTF-16. macOS has no limit, so ours counts on both.
pub const MAX_UNITS: usize = 1_280;
const SECRET_KEY: &str = "sb_secret_";
const SERVICE_ROLE: &str = "service_role";
const SCHEME: &str = "bearer";

/// Why a pasted value isn't taken. Never says anything about the value itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("nothing was entered")]
    Empty,
    #[error("the value is longer than {MAX_UNITS} characters")]
    TooLong,
    /// Not a single word of visible ASCII. A key broken over two lines would also slip past the checks for the next two.
    #[error("the value has characters that no key has")]
    NotAKey,
    #[error("service_role keys are not accepted")]
    ServiceRole,
    #[error("sb_secret_ keys are not accepted")]
    SecretKey,
}

/// A cleaned and checked value. Only this can be held or saved, so no way leads around the checks.
pub struct Secret(SecretString);

impl Secret {
    pub fn accept(pasted: &SecretString) -> Result<Self, Refused> {
        let value = clean(pasted.expose_secret());
        if value.is_empty() {
            return Err(Refused::Empty);
        }
        // Not only at the start: `NAME=sb_secret_…` copied from a settings file is the same key.
        if value.contains(SECRET_KEY) {
            return Err(Refused::SecretKey);
        }
        if is_service_role(value) {
            return Err(Refused::ServiceRole);
        }
        if value.encode_utf16().count() > MAX_UNITS {
            return Err(Refused::TooLong);
        }
        if !value.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(Refused::NotAKey);
        }
        Ok(Self(value.into()))
    }

    pub fn value(&self) -> &SecretString {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Secret(hidden)")
    }
}

/// Takes away what comes along when copying: spaces, line breaks, quotes, invisible characters and `Bearer `.
fn clean(pasted: &str) -> &str {
    let mut value = pasted.trim_matches(is_wrapping);
    while let Some((scheme, rest)) = value.split_at_checked(SCHEME.len())
        && scheme.eq_ignore_ascii_case(SCHEME)
        && (rest.is_empty() || rest.starts_with(is_wrapping))
    {
        value = rest.trim_matches(is_wrapping);
    }
    value
}

fn is_wrapping(letter: char) -> bool {
    let is_quote = matches!(letter, '"' | '\'' | '`' | '\u{2018}'..='\u{201f}');
    let is_invisible = matches!(letter, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    letter.is_whitespace() || letter.is_control() || is_quote || is_invisible
}

/// The role stands in the middle part of the JWT. The signature doesn't matter: nobody forges a key to have it refused.
/// Every part is read, whatever stands around the key.
fn is_service_role(value: &str) -> bool {
    let config = GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true);
    let engine = GeneralPurpose::new(&URL_SAFE, config);
    // As long as the value from the start, so that growing leaves no copy behind.
    let mut url_safe = Zeroizing::new(String::with_capacity(value.len()));
    url_safe.extend(value.chars().map(to_url_safe));
    url_safe.split('.').any(|part| {
        let claims = engine.decode(part).ok().map(Zeroizing::new).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        claims.is_some_and(|claims| claims.get("role").and_then(Value::as_str) == Some(SERVICE_ROLE))
    })
}

fn to_url_safe(letter: char) -> char {
    match letter {
        '+' => '-',
        '/' => '_',
        letter => letter,
    }
}

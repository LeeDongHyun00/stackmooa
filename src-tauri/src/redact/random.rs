//! Decides in one place whether something long is random, such as a key, or a name out of code.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::tokens::{TOKEN, replace};
use super::{Counts, pattern};

/// Random letters: this many with separators between them, or this many without. The same limits as in `logs.rs`.
const LONG: usize = 32;
const LONG_RUN: usize = 20;
/// So many letters of a long word have to look random. A constraint with a short hash at its end keeps its name.
const RANDOM_LETTERS: usize = 16;

/// A full stop at the end belongs to the sentence.
static WORD: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9_.-]{19,}[A-Za-z0-9_-]"));
/// Ordinary base64 also uses `+`, `/` and `=`.
static BASE64: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9+/]{20,}={0,2}"));
/// Chunks of a build carry a hash (`4bd1b696-9a2f3c4d5e6f7a8b.js`), and so do the addresses Vercel makes up.
static NO_SECRET: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\.(?:[cm]?[jt]sx?|css|map|json|html?|sql|rs|py|go|rsc|png|jpe?g|svg|webp|gif|ico|woff2?|wasm|vercel\.app)$"));

pub fn long_and_random(text: &str, counts: &mut Counts) -> String {
    let text = replace(&BASE64, text, counts, |found| {
        let word = &found[0];
        base64_in(word).map(|place| format!("{}{TOKEN}{}", &word[..place.start], &word[place.end..]))
    });
    replace(&WORD, &text, counts, |found| is_random_word(&found[0]).then(|| TOKEN.to_owned()))
}

fn is_random_word(word: &str) -> bool {
    let parts = || word.split(['_', '-', '.']).filter(|part| !is_name(part));
    if NO_SECRET.is_match(word) {
        return parts().any(|part| part.len() >= LONG);
    }
    parts().any(|part| part.len() >= LONG_RUN) || word.len() >= LONG && parts().map(str::len).sum::<usize>() >= RANDOM_LETTERS
}

/// A path has the same letters as base64, so the words in front of it and behind it stay.
fn base64_in(word: &str) -> Option<Range<usize>> {
    let has = |test: fn(&char) -> bool| word.contains(|letter| test(&letter));
    if !has(char::is_ascii_uppercase) || !has(char::is_ascii_lowercase) {
        return None;
    }
    if word.contains('+') || word.ends_with('=') {
        return has(char::is_ascii_digit).then_some(0..word.len());
    }
    // Without a slash it is one word, and `WORD` looks at it.
    let mut start = 0;
    let parts = word.split('/').map(|part| {
        let place = start..start + part.len();
        start = place.end + 1;
        place
    });
    let random: Vec<_> = parts.filter(|place| !is_name(&word[place.clone()])).collect();
    let letters: usize = random.iter().map(ExactSizeIterator::len).sum();
    let place = random.first()?.start..random.last()?.end;
    (random.len() > 1 && letters >= RANDOM_LETTERS && place.len() >= LONG_RUN).then_some(place)
}

/// `createOrderWithItemsV2`, `idx`, `2024` and `v2`. Split at capitals and digits, a name falls into words, and a key
/// into crumbs.
pub fn is_name(part: &str) -> bool {
    const SHORT: usize = 3;
    const MOST_NUMBERS: usize = 2;
    let words = words(part);
    let letters: usize = words.iter().map(|word| word.len()).sum();
    if letters == 0 || part.len() <= SHORT {
        return true;
    }
    // On average three and a half letters or more
    let has_words = 2 * letters >= 7 * words.len();
    let numbers = part.split(|letter: char| !letter.is_ascii_digit()).filter(|number| !number.is_empty()).count();
    if numbers == 0 {
        return words.len() < 3 || has_many_letters_and_vowels(&words);
    }
    let is_one_word = part.trim_end_matches(|letter: char| letter.is_ascii_digit()).bytes().all(|letter| letter.is_ascii_alphabetic());
    let has_both_cases = part.contains(|letter: char| letter.is_ascii_uppercase()) && part.contains(|letter: char| letter.is_ascii_lowercase());
    has_words && numbers <= MOST_NUMBERS && words.iter().all(|word| is_speakable(word)) && (has_both_cases || is_one_word || part.len() < LONG_RUN)
}

/// `parseDbUrlFromEnvOrThrow` has short words too, but not many, and most have a vowel.
fn has_many_letters_and_vowels(words: &[&str]) -> bool {
    let letters: usize = words.iter().map(|word| word.len()).sum();
    let is_shortened = |word: &str| word.len() > 2 && word.bytes().all(|letter| letter.is_ascii_uppercase());
    let with_vowel = words.iter().filter(|word| word.contains(is_vowel) || is_shortened(word)).count();
    let unspeakable = words.iter().filter(|word| !is_speakable(word)).count();
    // On average 2.8 letters, three of four words with a vowel, at most one of four that nobody can say
    5 * letters >= 14 * words.len() && !is_crumbly(words) && 4 * with_vowel >= 3 * words.len() && 4 * unspeakable <= words.len()
}

/// More than two of five words have only one or two letters.
fn is_crumbly(words: &[&str]) -> bool {
    5 * words.iter().filter(|word| word.len() < 3).count() > 2 * words.len()
}

fn is_vowel(letter: char) -> bool {
    "aeiouyAEIOUY".contains(letter)
}

/// `getURLForItems2` → `get`, `URL`, `For`, `Items`
fn words(part: &str) -> Vec<&str> {
    let bytes = part.as_bytes();
    let is = |at: usize, test: fn(&u8) -> bool| bytes.get(at).is_some_and(test);
    let starts = |at: usize| {
        let after_letter = at > 0 && is(at - 1, u8::is_ascii_alphabetic);
        let is_capital = is(at, u8::is_ascii_uppercase);
        !after_letter || is_capital && (is(at - 1, u8::is_ascii_lowercase) || is(at + 1, u8::is_ascii_lowercase))
    };
    let mut words = Vec::new();
    let mut start = 0;
    for at in 0..=bytes.len() {
        let ends = !is(at, u8::is_ascii_alphabetic) || starts(at);
        if ends && at > start && is(start, u8::is_ascii_alphabetic) {
            words.push(&part[start..at]);
        }
        if ends {
            start = at + usize::from(!is(at, u8::is_ascii_alphabetic));
        }
    }
    words
}

/// Has vowels, and not too many other letters in a row
fn is_speakable(word: &str) -> bool {
    const SHORT: usize = 4;
    const MOST_IN_A_ROW: usize = 4;
    let vowels = word.chars().filter(|letter| is_vowel(*letter)).count();
    word.len() <= SHORT || vowels * 7 >= word.len() && word.split(is_vowel).all(|others| others.len() <= MOST_IN_A_ROW)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_name_into_its_words() {
        assert_eq!(words("getURLForItems2go"), ["get", "URL", "For", "Items", "go"]);
        assert_eq!(words("b2b"), ["b", "b"]);
        assert!(words("2024").is_empty());
    }

    #[test]
    fn knows_names_from_keys() {
        let names = "handleStripeWebhookV2Event createOrderWithItemsV2 convertBase64ToArrayBuffer processStripeWebhookEventV2Handler \
            useOptimisticUpdate2WithRollback getS3PresignedUploadUrlV2 generateMetadataForI18nRoutes verifyHmacSha256Signature \
            decodeUtf8StringFromBase64 getServerSideProps2024 computeSha256HashOfBuffer PrismaClientKnownRequestError \
            internationalization2 b2b v2 2024 getURLForItemsByIdOrSlug parseDbUrlFromEnvOrThrow getXMLHttpRequestStatusText dangerouslySetInnerHTML fetchTop10ProductsByCategory";
        for name in names.split_whitespace() {
            assert!(is_name(name), "{name}");
        }
        for key in [
            "0a1B2c3D4e5F6g7H8i9J0k1L",
            "9f86d081884c7d659a2f",
            "aBcDeFgHiJkLmNoPqRsTuVwX",
            "x7kq2mvbwrtzphsdgfnl",
            "MZXW6YTBOI2DCMRTGQ3A",
            "Hous7Gard8Wind9Tabl1",
        ] {
            assert!(!is_name(key), "{key}");
        }
    }
}

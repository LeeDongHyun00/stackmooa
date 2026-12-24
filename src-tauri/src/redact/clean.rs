//! Removes what can't be seen (security chapter 7). It comes first, because an invisible character inside a token would hide it from the patterns.

use std::sync::LazyLock;

use regex::Regex;

use super::tokens::TOKEN;
use super::{MAX_CHARS, MAX_INPUT, pattern};

const LONGEST_PASSWORD: usize = 256;

/// Colours and other commands for a terminal. Without the escape character their rest would stick to the next word.
static TERMINAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[ -/]+[0-~]"));

pub fn clean(text: &str) -> String {
    TERMINAL.replace_all(text, "").chars().filter_map(visible).collect()
}

/// Whatever separates words stays as a space, so that two words don't become one.
fn visible(letter: char) -> Option<char> {
    match letter {
        '\t' | '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some(' '),
        letter if letter.is_control() || is_invisible(letter) => None,
        letter => Some(letter),
    }
}

/// Zero-width characters, direction marks and tags: what Unicode calls "default ignorable", and the marks for notes between lines.
fn is_invisible(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}'
    )
}

/// Ten times what is kept. The last word goes too: it may be half a token. So does an address at the end whose
/// password has a space in it.
pub fn shorten(text: String) -> String {
    let Some((end, _)) = text.char_indices().nth(MAX_INPUT) else { return text };
    let Some((whole_words, _)) = text[..end].rsplit_once(' ') else { return TOKEN.to_owned() };
    let is_open = |start: &usize| whole_words.len() - start < LONGEST_PASSWORD && !whole_words[*start..].contains('@');
    let end = whole_words.rfind("://").filter(is_open).unwrap_or(whole_words.len());
    whole_words[..end].to_owned()
}

/// Never leaves half a mask, because the next round would mask and count it again.
pub fn cut(text: &str) -> &str {
    let Some((end, _)) = text.char_indices().nth(MAX_CHARS) else { return text };
    let kept = &text[..end];
    match kept.rfind('[') {
        Some(start) if is_mask(&text[start..]) && !kept[start..].contains(']') => &kept[..start],
        _ => kept,
    }
}

fn is_mask(text: &str) -> bool {
    super::MASKS.iter().any(|mask| text.starts_with(mask))
}

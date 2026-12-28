//! What a person wrote, over several lines. The masking reads one line at a time, and a secret can go over several. So the text is
//! looked at in two ways: each line alone, and across the line breaks. A word stays only if every look shows it.

use std::ops::Range;

use super::masked::{CUT, Masker};
use crate::redact::{MAX_CHARS, Masked, clean};

/// What the masking writes for a secret
const TOKEN: &str = "[토큰]";
/// How far apart the looks across the line breaks begin. The masking keeps four times as much of each, so every line break has at
/// least one such stretch before it and two behind it in one of the looks.
const STEP: usize = MAX_CHARS / 4;

/// The words of the whole text, and which of them a look across the line breaks hid
struct Words<'a> {
    words: Vec<&'a str>,
    is_hidden: Vec<bool>,
    /// What came out of each look, word by word
    looks: Vec<Vec<String>>,
}

pub fn masked(masker: &mut Masker<'_>, text: &str) -> String {
    let lines: Vec<String> = text.trim().lines().map(clean).collect();
    let whole = lines.join(" ");
    let all = Words::look(masker, &whole);
    let (mut from, mut is_open, mut said) = (0, false, Vec::new());
    for line in &lines {
        let range = from..from + line.split_whitespace().count();
        from = range.end;
        let alone = masker.redact(line);
        let is_all_hidden = !range.is_empty() && all.is_hidden[range.clone()].iter().all(|is_hidden| *is_hidden);
        let is_kept = all.says_the_same(&range, &alone);
        let (now, tokens) = if is_kept { (String::new(), 0) } else { all.without_hidden(&range, &alone) };
        // The next line of the same secret is not another one.
        if is_open && is_all_hidden && (if is_kept { alone.text.as_str() } else { &now }) == TOKEN {
            continue;
        }
        let now = if is_kept {
            masker.keep(alone)
        } else {
            masker.count_tokens(tokens);
            now
        };
        is_open = range.end > range.start && all.is_hidden[range.end - 1] && now.ends_with(TOKEN);
        said.push(now);
    }
    said.join("\n")
}

/// Which of these words came out as they went in. The others were masked, or stuck to something that was.
fn shown(words: &[&str], out: &[String]) -> Vec<usize> {
    let mut next = 0;
    let find = |word: &String| {
        let at = next + words[next..].iter().position(|one| one == word)?;
        next = at + 1;
        Some(at)
    };
    out.iter().filter_map(find).collect()
}

fn words_of(masked: &Masked) -> Vec<String> {
    masked.text.as_str().split_whitespace().map(str::to_owned).collect()
}

impl<'a> Words<'a> {
    fn look(masker: &Masker<'_>, whole: &'a str) -> Self {
        let words: Vec<&str> = whole.split_whitespace().collect();
        let letters: Vec<char> = whole.chars().collect();
        let (mut is_hidden, mut looks) = (vec![false; words.len()], Vec::new());
        for start in (0..letters.len()).step_by(STEP) {
            let is_inside = start > 0 && !letters[start - 1].is_whitespace() && !letters[start].is_whitespace();
            let before: String = letters[..start].iter().collect();
            // A word that began before is counted there, and only its end would be seen here.
            let first = before.split_whitespace().count();
            let masked = masker.redact(&letters[start..].iter().collect::<String>());
            let mut out = words_of(&masked);
            if masked.is_cut {
                out.pop();
            }
            let seen: Vec<usize> = shown(&words[first..], &out[usize::from(is_inside).min(out.len())..]).into_iter().map(|at| first + at).collect();
            let end = if masked.is_cut { seen.last().map_or(first, |last| last + 1) } else { words.len() };
            for (at, is_hidden) in is_hidden.iter_mut().enumerate().take(end).skip(first) {
                *is_hidden |= seen.binary_search(&at).is_err();
            }
            looks.push(out);
        }
        Self { words, is_hidden, looks }
    }

    /// Whether the line alone hides all that the looks across the line breaks hide, and leaves nothing else behind of a word.
    fn says_the_same(&self, range: &Range<usize>, alone: &Masked) -> bool {
        if !self.is_hidden[range.clone()].contains(&true) {
            return true;
        }
        let out = words_of(alone);
        let shows_hidden = shown(&self.words[range.clone()], &out).into_iter().any(|at| self.is_hidden[range.start + at]);
        !shows_hidden && !out.is_empty() && self.looks.iter().any(|look| look.windows(out.len()).any(|part| part == out))
    }

    /// The line with only the words that every look shows, and how often something is missing
    fn without_hidden(&self, range: &Range<usize>, alone: &Masked) -> (String, u32) {
        let mut out = words_of(alone);
        if alone.is_cut {
            out.pop();
        }
        let seen = shown(&self.words[range.clone()], &out);
        let end = if alone.is_cut { seen.last().map_or(0, |last| last + 1) } else { range.len() };
        let (mut line, mut tokens): (Vec<&str>, u32) = (Vec::new(), 0);
        for at in 0..end {
            if seen.binary_search(&at).is_ok() && !self.is_hidden[range.start + at] {
                line.push(self.words[range.start + at]);
            } else if line.last() != Some(&TOKEN) {
                line.push(TOKEN);
                tokens += 1;
            }
        }
        let text = line.join(" ");
        (if alone.is_cut { format!("{text}{CUT}") } else { text }, tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::{MaskCount, MaskKind};

    fn asked(text: &str) -> (String, Vec<MaskCount>) {
        let mut masker = Masker::new(&[]);
        (masker.question(text), masker.counts())
    }

    fn tokens(count: u32) -> Vec<MaskCount> {
        vec![MaskCount { kind: MaskKind::Token, count }]
    }

    #[test]
    fn a_question_keeps_its_lines_and_loses_what_is_personal() {
        let (text, counts) = asked("왜 mina@example.com 만 안 될까요?\n\n언니는 jisu@example.com 이에요.\n");
        assert_eq!(text, "왜 [이메일] 만 안 될까요?\n\n언니는 [이메일] 이에요.");
        assert_eq!(counts, [MaskCount { kind: MaskKind::Email, count: 2 }]);
    }

    #[test]
    fn a_secret_that_goes_over_several_lines_is_found_and_counted_once() {
        let key = "이 키예요\n-----BEGIN PRIVATE KEY-----\nMIIEvQ\nabc123\nxyz789\n-----END PRIVATE KEY-----\n맞나요?";
        assert_eq!(asked(key), ("이 키예요\n[토큰]\n맞나요?".to_owned(), tokens(1)));
        assert_eq!(asked("password=\nhunter2secret\n왜 안 되죠?"), ("password=\n[토큰]\n왜 안 되죠?".to_owned(), tokens(1)));
    }

    /// Two lines read as one can hide less than each of them alone.
    #[test]
    fn what_a_line_hides_is_not_shown_by_the_whole() {
        assert_eq!(asked("API_KEY = opensesame\nwhy does this fail?"), ("API_KEY = [토큰]\nwhy does this fail?".to_owned(), tokens(1)));
        let (text, counts) = asked("token: 'oops\nsecret: 'open sesame'");
        for part in ["oops", "open", "sesame"] {
            assert!(!text.contains(part), "{part} in {text}");
        }
        assert_eq!(counts, tokens(2));
    }

    #[test]
    fn a_secret_behind_a_long_line_or_a_long_question_is_found_too() {
        let long = "이 줄은 길지만 비밀이 아니에요\n".repeat(190);
        assert_eq!(asked(&long), (long.trim().to_owned(), Vec::new()), "a long question stays as it is");
        let words = |letters: usize| "가나다 ".repeat(letters / 4);
        let one = |letters: usize| "x".repeat(letters);
        let lines = [0, 60, 125, 190].map(|lines| "이 줄은 길지만 비밀이 아니에요\n".repeat(lines));
        let wide = [vec![2020], vec![900, 1200], vec![1500], vec![1990], vec![2500], vec![3900], vec![500, 500, 500], vec![1000, 1000]];
        let wide = wide.iter().flat_map(|all| {
            [all.iter().map(|one| words(*one)).collect::<Vec<_>>().join("\n"), all.iter().map(|letters| one(*letters)).collect::<Vec<_>>().join("\n")]
        });
        for before in lines.into_iter().chain(wide) {
            for after in ["", "\n이게 맞나요?"] {
                let (text, _) = asked(&format!("{before}password=\nhunter2secret{after}"));
                assert!(!text.contains("hunter2secret"), "after {} letters: {text}", before.chars().count());
                assert!(text.ends_with(after), "{text}");
            }
        }
    }

    /// Whatever stands around it, and wherever the looks begin
    #[test]
    fn no_place_in_a_question_shows_a_secret_of_two_lines() {
        for before in (0..3900).step_by(37) {
            let start: String = "ab cde fghi ".chars().cycle().take(before).collect();
            let (text, _) = asked(&format!("{start}\npassword=\nhunter2secret\n왜 안 되죠?"));
            assert!(!text.contains("hunter2secret") && text.ends_with("왜 안 되죠?"), "after {before} letters: {text}");
        }
    }

    /// The rule itself: a word that comes out was shown by its line alone and by the whole read as one line.
    #[test]
    fn what_one_way_hides_the_other_never_shows() {
        const PARTS: [&str; 14] = [
            "API_KEY = opensesame",
            "why does this fail?",
            "token: 'oops",
            "secret: 'open sesame'",
            "password=",
            "hunter2secret",
            "-----BEGIN PRIVATE KEY-----",
            "MIIEvQabc",
            "-----END PRIVATE KEY-----",
            "postgres://me:pa ss",
            "word@db.example.com/x",
            "mina@example.com 만",
            "+82 10-1234",
            "5678 로요",
        ];
        let masker = Masker::new(&[]);
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        for number in 0..PARTS.len().pow(3) {
            let lines = [number % 14, number / 14 % 14, number / 196].map(|at| PARTS[at]);
            let alone: Vec<String> = lines.iter().flat_map(|line| words(masker.redact(line).text.as_str())).collect();
            let whole = words(masker.redact(&lines.join(" ")).text.as_str());
            for word in words(&asked(&lines.join("\n")).0).iter().filter(|word| *word != TOKEN) {
                let is_part_of_mask = word.contains('[') && (alone.contains(word) || whole.contains(word));
                assert!(is_part_of_mask || alone.contains(word) && whole.contains(word), "{word} of {lines:?}");
            }
        }
    }

    #[test]
    fn a_line_that_is_too_long_shows_that_its_end_is_missing() {
        let (text, counts) = asked(&"가 나 ".repeat(800));
        assert!(text.ends_with(CUT) && text.chars().count() <= MAX_CHARS + 1);
        assert!(counts.is_empty());
    }

    #[test]
    fn a_hidden_word_reads_like_the_masking_itself() {
        assert_eq!(asked("sb_secret_abcdefghijklmnopqrstuvwx").0, TOKEN);
    }
}

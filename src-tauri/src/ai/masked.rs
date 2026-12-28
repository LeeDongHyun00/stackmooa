//! Masks a text before a person can copy or send it (docs/stage1/05-security.md, chapter 4), and counts what was masked.

use crate::contracts::ipc::MaskCount;
use crate::redact::{KnownProject, MAX_CHARS, Masked, Purpose, redact};

/// Half of what the masking keeps of one text
const PIECE: usize = MAX_CHARS / 2;
/// Shows that the end of a line is missing.
const CUT: char = '…';

pub struct Masker<'a> {
    projects: &'a [KnownProject<'a>],
    counts: Vec<MaskCount>,
}

impl<'a> Masker<'a> {
    pub fn new(projects: &'a [KnownProject<'a>]) -> Self {
        Self { projects, counts: Vec::new() }
    }

    /// One line of the app's own. Line breaks in a name become spaces, so a secret can't hide behind one.
    pub fn line(&mut self, text: &str) -> String {
        let masked = self.redact(text);
        self.keep(masked)
    }

    /// What the person wrote, line by line. If it reads differently when masked as a whole, a secret goes over several lines. Then the
    /// line breaks go, and what is too long is cut.
    pub fn question(&mut self, text: &str) -> String {
        let raw: Vec<&str> = text.trim().lines().collect();
        let lines: Vec<Masked> = raw.iter().map(|line| self.redact(line)).collect();
        if !self.is_whole(&raw, &lines) {
            let whole = self.redact(&raw.join(" "));
            return self.keep(whole);
        }
        lines.into_iter().map(|line| self.keep(line)).collect::<Vec<_>>().join("\n")
    }

    /// The masking reads a limited length, so a long text is compared in pieces. Each begins before the last one ends.
    fn is_whole(&self, raw: &[&str], lines: &[Masked]) -> bool {
        let mut since_start = PIECE;
        raw.iter().enumerate().all(|(start, line)| {
            let is_start = since_start >= PIECE;
            since_start = if is_start { 0 } else { since_start } + line.chars().count() + 1;
            if !is_start {
                return true;
            }
            let together = self.redact(&raw[start..].join(" "));
            let apart = lines[start..].iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join(" ");
            if together.is_cut { apart.starts_with(together.text.as_str()) } else { apart == together.text.as_str() }
        })
    }

    pub fn counts(self) -> Vec<MaskCount> {
        self.counts
    }

    fn redact(&self, text: &str) -> Masked {
        redact(text, Purpose::Send, self.projects)
    }

    fn keep(&mut self, masked: Masked) -> String {
        for found in masked.masked {
            match self.counts.iter_mut().find(|one| one.kind == found.kind) {
                Some(one) => one.count = one.count.saturating_add(found.count),
                None => self.counts.push(found),
            }
        }
        if masked.is_cut { format!("{}{CUT}", masked.text) } else { masked.text.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::MaskKind;

    fn asked(text: &str) -> (String, Vec<MaskCount>) {
        let mut masker = Masker::new(&[]);
        (masker.question(text), masker.counts())
    }

    #[test]
    fn a_question_keeps_its_lines_and_loses_what_is_personal() {
        let (text, counts) = asked("왜 mina@example.com 만 안 될까요?\n\n언니는 jisu@example.com 이에요.\n");
        assert_eq!(text, "왜 [이메일] 만 안 될까요?\n\n언니는 [이메일] 이에요.");
        assert_eq!(counts, [MaskCount { kind: MaskKind::Email, count: 2 }]);
    }

    #[test]
    fn a_secret_that_goes_over_several_lines_is_found() {
        let secret = "MIIEvQ\nabc123\nxyz789";
        let (text, counts) = asked(&format!("이 키예요\n-----BEGIN PRIVATE KEY-----\n{secret}\n-----END PRIVATE KEY-----\n맞나요?"));
        assert!(secret.lines().all(|part| !text.contains(part)), "{text}");
        assert!(text.starts_with("이 키예요") && text.ends_with("맞나요?") && !text.contains('\n'), "{text}");
        assert_eq!(counts, [MaskCount { kind: MaskKind::Token, count: 1 }]);
        let (text, _) = asked("password=\nhunter2secret");
        assert!(!text.contains("hunter2secret"), "{text}");
    }

    #[test]
    fn a_secret_at_the_end_of_a_long_question_is_found_too() {
        let long = "이 줄은 길지만 비밀이 아니에요\n".repeat(190);
        assert_eq!(asked(&long).0, long.trim(), "a long question stays as it is");
        for lines in [0, 60, 125, 190] {
            let before = "이 줄은 길지만 비밀이 아니에요\n".repeat(lines);
            let (text, _) = asked(&format!("{before}password=\nhunter2secret"));
            assert!(!text.contains("hunter2secret"), "after {lines} lines: {text}");
        }
    }

    #[test]
    fn a_line_that_is_too_long_shows_that_its_end_is_missing() {
        let (text, counts) = asked(&"가 나 ".repeat(800));
        assert!(text.ends_with(CUT) && text.chars().count() <= MAX_CHARS + 1);
        assert!(counts.is_empty());
    }
}

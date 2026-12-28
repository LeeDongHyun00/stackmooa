//! Masks a text before a person can copy or send it (docs/stage1/05-security.md, chapter 4), and counts what was masked.

use super::question;
use crate::contracts::ipc::{MaskCount, MaskKind};
use crate::redact::{KnownProject, Masked, Purpose, redact};

/// Shows that the end of a line is missing.
pub(super) const CUT: char = '…';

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

    /// What the person wrote. It keeps its lines.
    pub fn question(&mut self, text: &str) -> String {
        question::masked(self, text)
    }

    pub(super) fn count_tokens(&mut self, count: u32) {
        if count > 0 {
            self.count(MaskCount { kind: MaskKind::Token, count });
        }
    }

    pub fn counts(self) -> Vec<MaskCount> {
        self.counts
    }

    pub(super) fn redact(&self, text: &str) -> Masked {
        redact(text, Purpose::Send, self.projects)
    }

    pub(super) fn keep(&mut self, masked: Masked) -> String {
        masked.masked.into_iter().for_each(|found| self.count(found));
        if masked.is_cut { format!("{}{CUT}", masked.text) } else { masked.text.to_string() }
    }

    fn count(&mut self, found: MaskCount) {
        match self.counts.iter_mut().find(|one| one.kind == found.kind) {
            Some(one) => one.count = one.count.saturating_add(found.count),
            None => self.counts.push(found),
        }
    }
}

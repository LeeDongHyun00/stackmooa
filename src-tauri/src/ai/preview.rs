//! Writes one finding down so that a person can paste it into an AI.

use crate::contracts::common::MessageParam;
use crate::contracts::screen::{Evidence, Finding};
use crate::texts::Speech;

const EVIDENCE: &str = "ui.evidence";

/// What happened, what it means, the numbers behind it, what it is about, and the question.
pub fn write(finding: &Finding, question: Option<&str>, speech: &Speech) -> String {
    let what = format!("{}\n{}", speech.say(&finding.title), speech.say(&finding.impact));
    let proof = std::iter::once(format!("{}:", speech.word(EVIDENCE))).chain(finding.evidence.iter().map(|one| line(one, speech)));
    let subjects = finding.question.iter().flat_map(|asked| &asked.subjects).map(|one| format!("- {}", one.label));
    let parts = [what, joined(proof), joined(subjects), question.unwrap_or_default().trim().to_owned()];
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn joined(lines: impl Iterator<Item = String>) -> String {
    lines.collect::<Vec<_>>().join("\n")
}

/// A number never stands without the time it was counted over (10-7).
fn line(one: &Evidence, speech: &Speech) -> String {
    let over = |seconds: Option<u32>| seconds.map_or_else(String::new, |seconds| format!(" ({})", speech.show(&MessageParam::Duration(seconds.into()))));
    let compared = one.compare.as_ref().map(|than| format!(", {} {}{}", speech.say(&than.label), speech.show(&than.value), over(than.window_sec)));
    format!("- {}: {}{}{}", speech.say(&one.label), speech.show(&one.value), over(one.window_sec), compared.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::Locale;
    use crate::demo;

    fn finding(scene: &str, step: usize) -> Finding {
        demo::tests::scenes().into_iter().find(|one| one.id == scene).unwrap().steps.swap_remove(step).expected.findings.swap_remove(0)
    }

    #[test]
    fn every_finding_of_the_demo_reads_whole_in_both_languages() {
        let mut texts = 0;
        for step in demo::tests::scenes().iter().flat_map(|scene| &scene.steps) {
            let expected = &step.expected;
            let named =
                || expected.groups.iter().map(|one| (one.id.0.as_str(), &one.label)).chain(expected.nodes.iter().map(|one| (one.id.0.as_str(), &one.label)));
            for (finding, locale) in expected.findings.iter().flat_map(|one| [(one, Locale::Ko), (one, Locale::En)]) {
                let text = write(finding, Some("왜?"), &Speech::new(locale, named()));
                assert!(!text.contains(['{', '}']) && !text.contains("@r") && !text.contains("\n\n\n"), "{text}");
                assert!(text.ends_with("\n\n왜?") && !text.contains(&finding.title.key), "{text}");
                assert_eq!(
                    text.lines().filter(|line| line.starts_with("- ")).count(),
                    finding.evidence.len() + finding.question.as_ref().map_or(0, |asked| asked.subjects.len())
                );
                texts += 1;
            }
        }
        assert!(texts > 0);
    }

    #[test]
    fn says_what_the_numbers_were_counted_over() {
        let mut finding = finding("deploy-regression", 3);
        let speech = Speech::new(Locale::En, []);
        for one in finding.evidence.iter().filter(|one| one.window_sec.is_some()) {
            let over = speech.show(&MessageParam::Duration(one.window_sec.unwrap().into()));
            assert!(line(one, &speech).contains(&format!("({over})")), "{}", line(one, &speech));
        }
        assert!(finding.evidence.iter().any(|one| one.window_sec.is_some()) && finding.evidence.iter().any(|one| one.compare.is_some()));
        finding.question = None;
        assert!(!write(&finding, None, &speech).ends_with('\n'));
    }
}

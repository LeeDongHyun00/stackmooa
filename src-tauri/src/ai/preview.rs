//! Writes one finding down so that a person can paste it into an AI.

use super::masked::Masker;
use crate::contracts::common::MessageParam;
use crate::contracts::ipc::MaskCount;
use crate::contracts::screen::{Evidence, Finding};
use crate::redact::KnownProject;
use crate::texts::Speech;

const EVIDENCE: &str = "ui.evidence";
/// The window says the same beside a problem that nobody can confirm at the moment.
const UNCONFIRMED: &str = "card.unconfirmed";

/// The text, and what was masked in it
pub struct Written {
    pub text: String,
    pub masked: Vec<MaskCount>,
}

/// What happened, what it means, what the app is not sure of, the numbers behind it, what it is about, and the question. Names and values come from outside,
/// so every line is masked, and the question as well.
pub fn write(finding: &Finding, question: Option<&str>, speech: &Speech, projects: &[KnownProject<'_>]) -> Written {
    let mut masker = Masker::new(projects);
    let doubts = finding.doubt.iter().map(|doubt| speech.say(doubt)).chain(finding.unconfirmed_since.iter().map(|_| speech.word(UNCONFIRMED).to_owned()));
    let what = [speech.say(&finding.title), speech.say(&finding.impact)].into_iter().chain(doubts).collect();
    let proof = std::iter::once(format!("{}:", speech.word(EVIDENCE))).chain(finding.evidence.iter().map(|one| line(one, speech))).collect();
    let subjects = finding.question.iter().flat_map(|asked| &asked.subjects).map(|one| format!("- {}", one.label)).collect();
    let parts = [what, proof, subjects].map(|lines: Vec<String>| lines.iter().map(|line| masker.line(line)).collect::<Vec<_>>().join("\n"));
    let asked = masker.question(question.unwrap_or_default());
    let text = parts.into_iter().chain([asked]).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n");
    Written { text, masked: masker.counts() }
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
    use crate::contracts::ipc::{Locale, MaskKind};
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
                let Written { text, masked } = write(finding, Some("왜?"), &Speech::new(locale, named()), &[]);
                assert!(masked.is_empty(), "nothing personal is in the demo: {text}");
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

    /// An AI that is told of a deployment and not of the doubt blames the wrong one.
    #[test]
    fn every_doubt_the_window_shows_is_in_the_text() {
        let steps: Vec<_> = demo::tests::scenes().into_iter().flat_map(|scene| scene.steps).collect();
        let findings: Vec<_> = steps.iter().flat_map(|step| &step.expected.findings).collect();
        assert!(findings.iter().any(|one| one.doubt.is_some()) && findings.iter().any(|one| one.doubt.is_none()));
        for (finding, locale) in findings.into_iter().flat_map(|one| [(one, Locale::Ko), (one, Locale::En)]) {
            let speech = Speech::new(locale, []);
            for since in [None, Some(finding.started_at.clone())] {
                let finding = Finding { unconfirmed_since: since.clone(), ..finding.clone() };
                let text = write(&finding, None, &speech, &[]).text;
                let has = |line: &str| text.lines().any(|one| one == line);
                assert!(finding.doubt.as_ref().is_none_or(|doubt| has(&speech.say(doubt))), "{text}");
                assert_eq!(has(crate::texts::text(locale, "card.unconfirmed")), since.is_some(), "{text}");
            }
        }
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
        assert!(!write(&finding, None, &speech, &[]).text.ends_with('\n'));
    }

    /// A name of the own service can hold anything.
    #[test]
    fn what_is_personal_leaves_every_part_of_the_text() {
        let id = "abcdefghijklmnopqrst";
        let mut finding = finding("open-table", 1);
        finding.title.params = Some([("count".to_owned(), MessageParam::Text(format!("https://{id}.supabase.co/x?key=1")))].into());
        finding.evidence[0].value = MessageParam::Text("mina@example.com\n010-1234-5678".to_owned());
        finding.question.as_mut().unwrap().subjects[0].label = "sb_secret_abcdefghijklmnopqrstuvwx".to_owned();
        let known = [KnownProject { provider_id: id, alias: "r2" }];
        let Written { text, masked } = write(&finding, Some("203.0.113.7 에서만 그래요"), &Speech::new(Locale::Ko, []), &known);
        for personal in [id, "key=1", "mina@", "1234-5678", "sb_secret_", "203.0.113.7"] {
            assert!(!text.contains(personal), "{personal} in {text}");
        }
        let kinds: Vec<MaskKind> = masked.iter().map(|one| one.kind).collect();
        for kind in [MaskKind::Email, MaskKind::Token, MaskKind::Ip] {
            assert!(kinds.contains(&kind), "{kind:?} in {kinds:?}");
        }
    }
}

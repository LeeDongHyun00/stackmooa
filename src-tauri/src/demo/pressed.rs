//! What the user pressed in the demo, and the screen that belongs to it.
//!
//! The scene file holds one screen for every combination that can be pressed, worked out by the reference engine. This only picks
//! one and writes down when it was pressed. "No" and "not sure" change nothing but the answer itself.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::SchemaVersion;
use crate::contracts::common::{IsoTime, TargetId};
use crate::contracts::demo::{DemoStep, DemoTouched};
use crate::contracts::ingest::SourceKind;
use crate::contracts::ipc::{AppError, FindingRef};
use crate::contracts::screen::{Answer, Finding, Glance, Headline, HomeSnapshot, QuestionMode, TargetDetail, TargetState, TimelineEntry};
use crate::errors;

/// Kept in memory only, with the virtual time of each press.
#[derive(Default)]
pub struct Pressed {
    folded: BTreeMap<String, IsoTime>,
    /// By the key of the subject
    answers: BTreeMap<String, (Answer, IsoTime)>,
}

/// The part of a step that pressing changes
struct Shown {
    headline: Headline,
    states: Vec<TargetState>,
    findings: Vec<Finding>,
    timeline: Vec<TimelineEntry>,
    glance: Glance,
}

impl Pressed {
    pub fn fold(&mut self, step: &DemoStep, which: &FindingRef, folded: bool) -> Result<Finding, AppError> {
        let finding = self.finding(step, which)?;
        if !can_fold(step, &finding.id) {
            return Err(errors::invalid_input());
        }
        if folded {
            self.folded.insert(finding.id, step.as_of.clone());
        } else {
            self.folded.remove(&finding.id);
        }
        self.finding(step, which)
    }

    /// `None` takes the answer back.
    pub fn answer(&mut self, step: &DemoStep, which: &FindingRef, keys: &[String], answer: Option<Answer>) -> Result<Finding, AppError> {
        let question = self.finding(step, which)?.question.ok_or_else(errors::invalid_input)?;
        let asked: BTreeSet<&str> = question.subjects.iter().map(|subject| subject.key.as_str()).collect();
        let answered: BTreeSet<&str> = keys.iter().map(String::as_str).collect();
        let is_whole = match question.mode {
            QuestionMode::Each => keys.len() == 1 && answered.is_subset(&asked),
            QuestionMode::Group => keys.len() == asked.len() && answered == asked,
        };
        if !is_whole || !answered.iter().all(|key| can_answer(step, key)) {
            return Err(errors::invalid_input());
        }
        for key in keys {
            match answer {
                Some(answer) => self.answers.insert(key.clone(), (answer, step.as_of.clone())),
                None => self.answers.remove(key),
            };
        }
        self.finding(step, which)
    }

    /// The finding as it looks now. The time tells apart findings that share an ID (9-5).
    pub fn finding(&self, step: &DemoStep, which: &FindingRef) -> Result<Finding, AppError> {
        let is_it = |one: &Finding| one.id == which.finding_id && one.started_at == which.opened_at;
        self.shown(step).findings.into_iter().find(is_it).ok_or_else(errors::not_found)
    }

    pub fn screen_of(&self, step: &DemoStep) -> HomeSnapshot {
        let Shown { headline, states, findings, timeline, glance } = self.shown(step);
        let same = &step.expected;
        HomeSnapshot {
            schema_version: SchemaVersion,
            mode: SourceKind::Demo,
            as_of: step.as_of.clone(),
            headline,
            groups: same.groups.clone(),
            nodes: same.nodes.clone(),
            edges: same.edges.clone(),
            flows: same.flows.clone(),
            states,
            findings,
            timeline,
            glance,
            monitor: same.monitor.clone(),
        }
    }

    pub fn detail_of(&self, step: &DemoStep, target: &TargetId) -> Result<TargetDetail, AppError> {
        let detail = step.expected.details.iter().find(|one| one.target == *target).ok_or_else(errors::not_found)?.clone();
        let shown = self.shown(step);
        let state = shown.states.into_iter().find(|one| one.target == *target).ok_or_else(errors::not_found)?;
        Ok(TargetDetail {
            target: detail.target,
            label: detail.label,
            findings: shown.findings.into_iter().filter(|one| state.finding_ids.contains(&one.id)).collect(),
            state,
            trends: detail.trends,
            facts: detail.facts,
            lists: detail.lists,
            coverage: detail.coverage,
            notes: detail.notes,
            console_url: detail.console_url,
        })
    }

    fn shown(&self, step: &DemoStep) -> Shown {
        let mut shown = self.touched(step).map_or_else(|| untouched(step), copy);
        for finding in &mut shown.findings {
            if let Some(at) = self.folded.get(&finding.id).filter(|_| finding.folded_at.is_some()) {
                finding.folded_at = Some(at.clone());
            }
            for subject in finding.question.iter_mut().flat_map(|question| &mut question.subjects) {
                if let Some((answer, at)) = self.answers.get(&subject.key) {
                    subject.answer = Some(*answer);
                    subject.answered_at = Some(at.clone());
                }
            }
        }
        shown
    }

    /// The screen of this combination. `None` if nothing that changes the screen of this step was pressed.
    fn touched<'a>(&self, step: &'a DemoStep) -> Option<&'a DemoTouched> {
        let folded: BTreeSet<&str> = self.folded.keys().map(String::as_str).filter(|id| can_fold(step, id)).collect();
        let is_intended = |(key, (answer, _)): (&'_ String, &(Answer, IsoTime))| *answer == Answer::Intended && can_answer(step, key);
        let intended: BTreeSet<&str> = self.answers.iter().filter(|one| is_intended(*one)).map(|(key, _)| key.as_str()).collect();
        if folded.is_empty() && intended.is_empty() {
            return None;
        }
        let found = step.expected.touched.iter().find(|one| is_same(&one.folded, &folded) && is_same(&one.intended, &intended));
        if found.is_none() {
            log::error!("the demo has no screen at {} for what was pressed", step.at_ms);
        }
        found
    }
}

fn can_fold(step: &DemoStep, id: &str) -> bool {
    step.expected.touched.iter().any(|one| one.folded.iter().any(|folded| folded == id))
}

fn can_answer(step: &DemoStep, key: &str) -> bool {
    step.expected.touched.iter().any(|one| one.intended.iter().any(|intended| intended == key))
}

fn is_same(written: &[String], pressed: &BTreeSet<&str>) -> bool {
    written.len() == pressed.len() && written.iter().all(|one| pressed.contains(one.as_str()))
}

fn copy(touched: &DemoTouched) -> Shown {
    let DemoTouched { headline, states, findings, timeline, glance, .. } = touched.clone();
    Shown { headline, states, findings, timeline, glance }
}

fn untouched(step: &DemoStep) -> Shown {
    let same = &step.expected;
    Shown {
        headline: same.headline.clone(),
        states: same.states.clone(),
        findings: same.findings.clone(),
        timeline: same.timeline.clone(),
        glance: same.glance.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::ErrorCode;
    use crate::demo::tests::scenes;

    fn all_steps() -> Vec<(String, DemoStep)> {
        scenes().into_iter().flat_map(|scene| scene.steps.into_iter().map(move |step| (format!("{} {}", scene.id, step.at_ms), step))).collect()
    }

    fn of(finding: &Finding) -> FindingRef {
        FindingRef { service_id: "demo".to_owned(), finding_id: finding.id.clone(), opened_at: finding.started_at.clone() }
    }

    fn asked(step: &DemoStep, key: &str) -> Finding {
        let has = |one: &&Finding| one.question.as_ref().is_some_and(|question| question.subjects.iter().any(|subject| subject.key == key));
        step.expected.findings.iter().find(has).unwrap().clone()
    }

    fn folds(step: &DemoStep, id: &str) -> FindingRef {
        of(step.expected.findings.iter().find(|one| one.id == id).unwrap())
    }

    /// Presses a combination the way the cards do: each subject alone, or the whole group.
    fn press(pressed: &mut Pressed, step: &DemoStep, wanted: &DemoTouched, answer: Option<Answer>) {
        for id in &wanted.folded {
            pressed.fold(step, &folds(step, id), answer.is_some()).unwrap();
        }
        let mut left = wanted.intended.clone();
        while let Some(key) = left.first().cloned() {
            let finding = asked(step, &key);
            let question = finding.question.as_ref().unwrap();
            let whole = question.subjects.iter().map(|subject| subject.key.clone()).collect();
            let keys: Vec<String> = if question.mode == QuestionMode::Each { vec![key] } else { whole };
            pressed.answer(step, &of(&finding), &keys, answer).unwrap();
            left.retain(|one| !keys.contains(one));
        }
    }

    /// The three fields that are filled in, taken out
    fn without_presses(mut findings: Vec<Finding>) -> Vec<Finding> {
        for finding in &mut findings {
            finding.folded_at = None;
            for subject in finding.question.iter_mut().flat_map(|question| &mut question.subjects) {
                (subject.answer, subject.answered_at) = (None, None);
            }
        }
        findings
    }

    fn assert_is(shown: &HomeSnapshot, step: &DemoStep, file: &Shown, at: &str) {
        assert_eq!((&shown.headline, &shown.states, &shown.timeline, &shown.glance), (&file.headline, &file.states, &file.timeline, &file.glance), "{at}");
        assert_eq!(without_presses(shown.findings.clone()), without_presses(file.findings.clone()), "{at}");
        let folded = |all: &[Finding]| all.iter().map(|one| one.folded_at.is_some()).collect::<Vec<_>>();
        assert_eq!(folded(&shown.findings), folded(&file.findings), "{at}");
        let same = &step.expected;
        assert_eq!(
            (&shown.groups, &shown.nodes, &shown.edges, &shown.flows, &shown.monitor),
            (&same.groups, &same.nodes, &same.edges, &same.flows, &same.monitor)
        );
        assert_eq!((shown.mode, &shown.as_of), (SourceKind::Demo, &step.as_of));
    }

    #[test]
    fn every_combination_of_every_step_shows_the_screen_of_the_file() {
        let mut combinations = 0;
        for (at, step) in all_steps() {
            assert_is(&Pressed::default().screen_of(&step), &step, &untouched(&step), &at);
            for wanted in &step.expected.touched {
                let mut pressed = Pressed::default();
                press(&mut pressed, &step, wanted, Some(Answer::Intended));
                let screen = pressed.screen_of(&step);
                assert_is(&screen, &step, &copy(wanted), &format!("{at} {:?} {:?}", wanted.folded, wanted.intended));
                for subject in screen.findings.iter().filter_map(|one| one.question.as_ref()).flat_map(|question| &question.subjects) {
                    let is_pressed = wanted.intended.contains(&subject.key);
                    assert_eq!(subject.answer, is_pressed.then_some(Answer::Intended), "{at}");
                    assert_eq!(subject.answered_at, is_pressed.then(|| step.as_of.clone()), "{at}");
                }
                press(&mut pressed, &step, wanted, None);
                assert_eq!(pressed.screen_of(&step), Pressed::default().screen_of(&step), "undoing brings {at} back");
                combinations += 1;
            }
        }
        assert!(combinations > 0);
    }

    #[test]
    fn what_was_pressed_lasts_into_the_next_steps_with_its_own_time() {
        for scene in scenes() {
            for (index, first) in scene.steps.iter().enumerate() {
                for wanted in &first.expected.touched {
                    let mut pressed = Pressed::default();
                    press(&mut pressed, first, wanted, Some(Answer::Intended));
                    for step in &scene.steps[index..] {
                        let still =
                            |all: &[String], here: fn(&DemoStep, &str) -> bool| all.iter().filter(|one| here(step, one)).cloned().collect::<BTreeSet<_>>();
                        let (folded, intended) = (still(&wanted.folded, can_fold), still(&wanted.intended, can_answer));
                        let same = |one: &&DemoTouched| {
                            one.folded.iter().cloned().collect::<BTreeSet<_>>() == folded && one.intended.iter().cloned().collect::<BTreeSet<_>>() == intended
                        };
                        let file = step.expected.touched.iter().find(same).map(copy);
                        assert_eq!(file.is_none(), folded.is_empty() && intended.is_empty(), "{} {}", scene.id, step.at_ms);
                        let screen = pressed.screen_of(step);
                        assert_is(&screen, step, &file.unwrap_or_else(|| untouched(step)), &format!("{} {}", scene.id, step.at_ms));
                        for finding in screen.findings.iter().filter(|one| folded.contains(&one.id)) {
                            assert_eq!(finding.folded_at.as_ref(), Some(&first.as_of));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_and_not_sure_change_only_the_answer() {
        for (at, step) in all_steps() {
            let Some(wanted) = step.expected.touched.iter().find(|one| !one.intended.is_empty()) else { continue };
            for answer in [Answer::NotIntended, Answer::Unsure] {
                let mut pressed = Pressed::default();
                press(&mut pressed, &step, &DemoTouched { folded: vec![], ..wanted.clone() }, Some(answer));
                let screen = pressed.screen_of(&step);
                assert_is(&screen, &step, &untouched(&step), &at);
                let answered =
                    screen.findings.iter().filter_map(|one| one.question.as_ref()).flat_map(|question| &question.subjects).filter(|one| one.answer.is_some());
                assert!(answered.map(|one| (one.answer, one.answered_at.clone())).all(|one| one == (Some(answer), Some(step.as_of.clone()))));
            }
        }
    }

    #[test]
    fn refuses_what_cannot_be_pressed() {
        let code = |result: Result<Finding, AppError>| result.unwrap_err().code;
        let (mut plain, mut groups, mut each) = (0, 0, 0);
        for (at, step) in all_steps() {
            for finding in &step.expected.findings {
                let (which, mut pressed) = (of(finding), Pressed::default());
                if !can_fold(&step, &finding.id) {
                    assert_eq!(code(pressed.fold(&step, &which, true)), ErrorCode::InvalidInput, "{at}");
                    plain += 1;
                }
                let elsewhere = [
                    FindingRef { opened_at: IsoTime("2000-01-01T00:00:00Z".to_owned()), ..which.clone() },
                    FindingRef { finding_id: "nothing".to_owned(), ..which.clone() },
                ];
                for other in elsewhere {
                    assert_eq!(code(pressed.fold(&step, &other, true)), ErrorCode::NotFound);
                    assert_eq!(code(pressed.answer(&step, &other, &[], None)), ErrorCode::NotFound);
                }
                let keys: Vec<String> = finding.question.iter().flat_map(|question| &question.subjects).map(|one| one.key.clone()).collect();
                let mut refused = vec![vec![], vec!["nothing".to_owned()], [keys.clone(), vec!["nothing".to_owned()]].concat()];
                match finding.question.as_ref().map(|question| question.mode) {
                    Some(QuestionMode::Group) if keys.len() > 1 => {
                        refused.extend([keys[1..].to_vec(), vec![keys[0].clone(); keys.len()]]);
                        groups += 1;
                    }
                    Some(QuestionMode::Each) if keys.len() > 1 => {
                        refused.push(keys);
                        each += 1;
                    }
                    _ => {}
                }
                for keys in refused {
                    assert_eq!(code(pressed.answer(&step, &which, &keys, Some(Answer::Intended))), ErrorCode::InvalidInput, "{at} {keys:?}");
                }
                assert!(pressed.folded.is_empty() && pressed.answers.is_empty(), "a refused press is not remembered");
            }
        }
        assert!(plain > 0 && groups > 0 && each > 0, "{plain} {groups} {each}");
    }

    /// No scene has such an address yet, so the scenes cannot show that it gets lost.
    #[test]
    fn a_card_keeps_the_address_of_the_console() {
        let (_, mut step) = all_steps().into_iter().find(|(_, step)| !step.expected.details.is_empty()).unwrap();
        let url = Some("https://supabase.com/dashboard".to_owned());
        step.expected.details[0].console_url.clone_from(&url);
        let target = step.expected.details[0].target.clone();
        assert_eq!(Pressed::default().detail_of(&step, &target).unwrap().console_url, url);
    }

    #[test]
    fn a_card_shows_its_state_and_findings_as_they_are_now() {
        for (at, step) in all_steps() {
            let screens = std::iter::once(None).chain(step.expected.touched.iter().map(Some));
            for wanted in screens {
                let mut pressed = Pressed::default();
                if let Some(wanted) = wanted {
                    press(&mut pressed, &step, wanted, Some(Answer::Intended));
                }
                let screen = pressed.screen_of(&step);
                for detail in &step.expected.details {
                    let card = pressed.detail_of(&step, &detail.target).unwrap();
                    assert_eq!(Some(&card.state), screen.states.iter().find(|one| one.target == detail.target), "{at}");
                    let own: Vec<_> = screen.findings.iter().filter(|one| card.state.finding_ids.contains(&one.id)).collect();
                    assert_eq!(card.findings.iter().collect::<Vec<_>>(), own, "{at}");
                    assert_eq!((&card.label, &card.trends, &card.facts), (&detail.label, &detail.trends, &detail.facts));
                    assert_eq!((&card.lists, &card.coverage, &card.console_url), (&detail.lists, &detail.coverage, &detail.console_url));
                }
            }
            let unknown = Pressed::default().detail_of(&step, &TargetId("nothing@r9".to_owned()));
            assert_eq!(unknown.unwrap_err().code, ErrorCode::NotFound);
        }
    }
}

// 데모가 화면에 보이는 모든 문장. validate.ts가 두 언어로 만들어 보고 빠진 번역을 찾는다.

import type { Label, Message } from "../../../docs/stage1/contracts/common.ts";
import type { DemoDetail, DemoScenario, DemoStep } from "../../../docs/stage1/contracts/demo.ts";
import type { Shown } from "./replay.ts";

const labelMessages = (labels: Label[]): Message[] => labels.flatMap((label) => ("key" in label ? [{ key: label.key }] : []));

function shownMessages({ headline, states, findings, timeline }: Shown): Message[] {
  return [
    headline.message, ...(headline.detail ? [headline.detail] : []), ...states.map((state) => state.summary),
    ...findings.flatMap((finding) => [
      finding.title, finding.impact, ...(finding.doubt ? [finding.doubt] : []), ...(finding.recovery ? [finding.recovery] : []), ...(finding.question ? [finding.question.prompt] : []),
      ...finding.evidence.flatMap((one) => [one.label, ...(one.compare ? [one.compare.label] : [])]),
    ]),
    ...timeline.map((entry) => entry.message),
  ];
}

/** 카드의 값도 화면이 문장으로 만든다. 아는 낱말(term)의 번역이 빠졌는지 보려고 값까지 문장에 넣어 본다. */
function detailMessages({ label, trends, facts, lists, coverage, notes = [] }: DemoDetail): Message[] {
  const reasons = coverage.flatMap((row) => [row.reason, row.verdictReason]).filter((reason) => reason !== null);
  return [
    ...labelMessages([label]), ...notes, ...trends.map((trend) => trend.label), ...facts.map((fact) => fact.label), ...lists.flatMap((list) => [list.label, ...(list.groups ?? []).map((group) => group.title)]),
    ...facts.flatMap(({ value }) => (value?.type === "term" ? [{ key: `term.${value.value}` }] : [])),
    ...coverage.flatMap((row) => [{ key: `item.${row.itemId}` }, { key: `verdict.${row.verdict}` }, { key: `capability.${row.capability}` }]), ...reasons.map((reason) => ({ key: `reason.${reason}` })),
  ];
}

function stepMessages({ caption, expected }: DemoStep): Message[] {
  const { groups, nodes, touched, details } = expected;
  return [caption, ...labelMessages([...groups, ...nodes].map((one) => one.label)), ...[expected, ...touched].flatMap(shownMessages), ...details.flatMap(detailMessages)];
}

export const demoMessages = (demo: DemoScenario): Message[] => [demo.title, demo.summary, ...demo.steps.flatMap(stepMessages)];

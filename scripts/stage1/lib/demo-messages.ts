// 데모가 화면에 보이는 모든 문장. validate.ts가 두 언어로 만들어 보고 빠진 번역을 찾는다.

import type { Label, Message } from "../../../docs/stage1/contracts/common.ts";
import type { DemoScenario, DemoStep } from "../../../docs/stage1/contracts/demo.ts";

const labelMessages = (labels: Label[]): Message[] => labels.flatMap((label) => ("key" in label ? [{ key: label.key }] : []));

function stepMessages({ caption, expected }: DemoStep): Message[] {
  const { groups, nodes, headline, states, findings, timeline } = expected;
  return [
    caption, headline.message, ...(headline.detail ? [headline.detail] : []), ...states.map((state) => state.summary),
    ...findings.flatMap((finding) => [finding.title, finding.impact, ...finding.evidence.map((one) => one.label)]),
    ...labelMessages([...groups, ...nodes].map((one) => one.label)), ...timeline.map((entry) => entry.message),
  ];
}

export const demoMessages = (demo: DemoScenario): Message[] => [demo.title, demo.summary, ...demo.steps.flatMap(stepMessages)];

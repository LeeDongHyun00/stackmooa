// 브라우저 미리보기에서 접기, 답, 문서 열기에 답한다. 앱의 규칙은 Rust에 있고, 여기서는 바뀐 문제 하나만 돌려준다.

import type { DemoStep } from "../../../docs/stage1/contracts/demo.ts";
import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import type { PreviewAnswers } from "../../preview/rust.ts";

export function findingOf({ expected }: DemoStep, { findingId, openedAt }: FindingRef): Finding {
  const finding = expected.findings.find((one) => one.id === findingId && one.startedAt === openedAt);
  if (!finding) throw new Error(`이 단계에 없는 문제: ${findingId}`);
  return finding;
}

export const answers: PreviewAnswers = (step) => ({
  finding_fold: ({ folded, ...ref }) => ({ ...findingOf(step, ref), foldedAt: folded ? step.asOf : null }),
  intent_answer: ({ subjectKeys, answer, ...ref }) => {
    const finding = findingOf(step, ref);
    if (!finding.question) throw new Error(`묻지 않는 문제: ${ref.findingId}`);
    const subjects = finding.question.subjects.map((one) => (subjectKeys.includes(one.key) ? { ...one, answer, answeredAt: answer && step.asOf } : one));
    return { ...finding, question: { ...finding.question, subjects } };
  },
  link_open: () => null,
});

// Answers the commands about a problem in the preview of the browser. The rules are in Rust. Here only the changed problem comes back.

import type { DemoStep } from "../../../docs/stage1/contracts/demo.ts";
import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import type { PreviewAnswers } from "../../preview/rust.ts";

export function findingOf({ expected }: DemoStep, { findingId, openedAt }: FindingRef): Finding {
  const finding = expected.findings.find((one) => one.id === findingId && one.startedAt === openedAt);
  if (!finding) throw new Error(`no such problem in this step: ${findingId}`);
  return finding;
}

export const answers: PreviewAnswers = (step) => ({
  finding_fold: ({ folded, ...ref }) => ({ ...findingOf(step, ref), foldedAt: folded ? step.asOf : null }),
  intent_answer: ({ subjectKeys, answer, ...ref }) => {
    const finding = findingOf(step, ref);
    if (!finding.question) throw new Error(`nothing is asked about: ${ref.findingId}`);
    const subjects = finding.question.subjects.map((one) => (subjectKeys.includes(one.key) ? { ...one, answer, answeredAt: answer && step.asOf } : one));
    return { ...finding, question: { ...finding.question, subjects } };
  },
  link_open: () => null,
});

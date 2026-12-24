import { expect, test } from "vitest";
import { homeOf, stepOf } from "../../test/home.ts";
import { answers } from "./preview.ts";

const refOf = (demo: string, step: number, index = 0) => {
  const { id, startedAt } = homeOf(stepOf(demo, step)).findings[index]!;
  return { serviceId: "demo", findingId: id, openedAt: startedAt };
};

test("접고 답하는 명령은 바뀐 문제를 돌려준다", () => {
  expect(answers(stepOf("pause-risk", 1)).finding_fold!({ ...refOf("pause-risk", 1), folded: true }).foldedAt).not.toBeNull();
  const step = stepOf("open-table", 1);
  const [subject] = step.expected.findings[0]!.question!.subjects;
  const next = answers(step).intent_answer!({ ...refOf("open-table", 1), subjectKeys: [subject!.key], answer: "unsure" });
  expect(next.question!.subjects.map((one) => one.answer)).toEqual(["unsure", null]);
});

test("없는 문제에는 앱처럼 오류를 준다", () => {
  expect(() => answers(stepOf("normal", 0)).finding_fold!({ serviceId: "demo", findingId: "x", openedAt: "", folded: true })).toThrow();
  expect(answers(stepOf("normal", 0)).link_open!({ url: "https://supabase.com/docs" })).toBeNull();
});

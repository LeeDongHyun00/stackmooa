import { expect, test } from "vitest";
import { homeOf, stepOf } from "../../test/home.ts";
import { answers } from "./preview.ts";

const refOf = (demo: string, step: number) => {
  const { id, startedAt } = homeOf(stepOf(demo, step)).findings[0]!;
  return { serviceId: "demo", findingId: id, openedAt: startedAt };
};

test("putting away and answering give back the changed problem", () => {
  expect(answers(stepOf("pause-risk", 1)).finding_fold!({ ...refOf("pause-risk", 1), folded: true })).toMatchObject({ foldedAt: expect.any(String) });
  const step = stepOf("open-table", 1);
  const [subject] = step.expected.findings[0]!.question!.subjects;
  expect(answers(step).intent_answer!({ ...refOf("open-table", 1), subjectKeys: [subject!.key], answer: "unsure" })).toMatchObject({ question: { subjects: [{ answer: "unsure" }, { answer: null }] } });
});

test("a problem that is not there is an error, as in the app", () => {
  expect(() => answers(stepOf("normal", 0)).finding_fold!({ serviceId: "demo", findingId: "x", openedAt: "", folded: true })).toThrow();
});

import { useEffect, useMemo, useState } from "react";
import { DEMO_SERVICE_ID, type DemoStep } from "../../docs/stage1/contracts/demo.ts";
import type { SignsOfLife } from "../../docs/stage1/contracts/life.ts";
import type { Finding, HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { Window } from "../features/bar/Window.tsx";
import { homeOf } from "../test/home.ts";
import { type Answered, hearAnswers } from "./rust.ts";

export type NewState = "new-demo" | "new-own" | "new-people";

const nothing = (): void => undefined;
const HOUR_MS = 3_600_000;

/** A made-up day: saves by people, sign-ins, and an account that somebody made by hand */
function peopleOf(asOf: string): SignsOfLife {
  const at = (hours: number): string => new Date(Date.parse(asOf) - hours * HOUR_MS).toISOString();
  const act = { isLastKnown: true, isByServer: false, steps: [] };
  return {
    dayStart: at(9), readTo: at(0), isWhole: true, someMissing: false, saves: { kind: "seen" }, table: { name: "orders", isChosen: false },
    acts: [{ ...act, kind: "saved", name: "orders", count: 41, lastAt: at(0.2) }, { ...act, kind: "sign_in", name: "password", count: 12, lastAt: at(0.5) }, { ...act, kind: "new_account", name: "by_admin", count: 1, lastAt: at(3) }],
  };
}

/** Every subject with the last answer that it got */
function answeredBy(finding: Finding, all: Answered[], asOf: string): Finding {
  const { question } = finding;
  if (!question) return finding;
  const subjects = question.subjects.map((one) => {
    const at = all.findLastIndex(({ findingId, subjectKeys }) => findingId === finding.id && subjectKeys.includes(one.key));
    const answer = at < 0 ? one.answer : all[at]!.answer;
    return { ...one, answer, answeredAt: answer && new Date(Date.parse(asOf) + at).toISOString() };
  });
  return { ...finding, question: { ...question, subjects } };
}

/** The new window without its map. An answer to a question comes back as in the app: with the next picture. */
export function New({ state, step, name }: { state: NewState; step: DemoStep; name: string }) {
  // Everything in the window is told from the time of the picture. So an old one looks as it did then.
  const first = useMemo((): HomeSnapshot => ({ ...homeOf(step), mode: state === "new-demo" ? "demo" : "live" }), [state, step]);
  const [answers, setAnswers] = useState<Answered[]>([]);
  useEffect(() => hearAnswers((one) => setAnswers((before) => [...before, one])), []);
  const snapshot = { ...first, findings: first.findings.map((one) => answeredBy(one, answers, first.asOf)) };
  return <Window serviceId={DEMO_SERVICE_ID} snapshot={snapshot} name={state === "new-demo" ? name : "my-shop"} life={state === "new-people" ? peopleOf(first.asOf) : null} onConnect={nothing} onSettings={nothing} />;
}

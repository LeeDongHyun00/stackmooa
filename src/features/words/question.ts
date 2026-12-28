// What a question says: which one it is about, what else is asked, and what an answer does. Knows nothing about looks.

import type { Finding, QuestionSubject } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { isOfficial } from "../lead/findings.ts";
import type { Row } from "./Rows.tsx";

export interface QuestionContent {
  title: string;
  /** "Is it open on purpose? 1 of 2" */
  lead: string | null;
  rows: Row[];
  /** What the next answer is for. Empty when everything has one. */
  now: QuestionSubject[];
  /** What "undo" takes back: the last answer */
  last: QuestionSubject[];
  answered: number;
}

/** "public" is where every table lies that nobody put elsewhere. */
export const nameOfSubject = ({ label }: QuestionSubject): string => label.replace(/^public\./, "");

export function wordOfAnswer({ question }: Finding, answer: NonNullable<QuestionSubject["answer"]>): TextKey {
  return question?.prompt.key === "question.public" && answer === "intended" ? "answer.public_intended" : `answer.${answer}`;
}

const lastOf = (answered: QuestionSubject[], isEach: boolean): QuestionSubject[] =>
  isEach ? answered.toSorted((a, b) => (b.answeredAt ?? "").localeCompare(a.answeredAt ?? "")).slice(0, 1) : answered;

export function questionContent(finding: Finding, { t, say }: Speech): QuestionContent | null {
  const { question } = finding;
  if (!question) return null;
  const { subjects, prompt, mode } = question;
  const isEach = mode === "each";
  const left = subjects.filter((one) => one.answer === null);
  const answered = subjects.filter((one) => one.answer !== null);
  const now = isEach ? left.slice(0, 1) : left;
  const [first] = now;
  const count = (value: number) => ({ type: "count" as const, value });
  const saidOf = ({ answer }: QuestionSubject): string => t(answer ? wordOfAnswer(finding, answer) : "question.next");
  const others = (isEach ? subjects.filter((one) => one !== first) : first ? answered : subjects).map((one): Row => ({ name: nameOfSubject(one), text: saidOf(one) }));
  const names = now.map(nameOfSubject).join(", ");
  const isTable = isEach && first !== undefined && finding.title.key === "advisor.rls_disabled_in_public.title";
  const about = isTable ? [] : names ? [{ name: t("question.about"), text: names }] : [];
  return {
    title: !first ? t("question.done") : isTable ? t("question.open_table", { name: { type: "text", value: names } }) : say(finding.title),
    lead: first ? [say(prompt), ...(isEach && subjects.length > 1 ? [t("home.subject_of", { count: count(subjects.length), index: count(subjects.indexOf(first) + 1) })] : [])].join(" ") : null,
    rows: [
      ...about, ...others,
      { name: t("ui.impact"), text: say(finding.impact) },
      ...(isOfficial(finding) ? [{ name: t("ui.evidence"), text: t("ui.official_result") }] : []),
      { name: t("question.if_answered"), text: `${t("question.keeps")} ${t("ui.local_only")}` },
    ],
    now, last: lastOf(answered, isEach), answered: answered.length,
  };
}

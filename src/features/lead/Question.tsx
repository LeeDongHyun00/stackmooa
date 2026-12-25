import { useState } from "react";
import { ANSWERS, type Answer, type Finding, type QuestionSubject } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { Icon } from "../sheet/Icon.tsx";
import { isOfficial, keyOf, refOf } from "./findings.ts";
import { Refused } from "./Refused.tsx";
import { type Command, useCommand } from "./useCommand.ts";

interface QuestionProps { serviceId: string; finding: Finding }
type Send = (subjects: QuestionSubject[], answer: Answer | null) => void;

/** Beside the answer there is room for two of the subjects. */
const ROOM = 2;
const isIntended = ({ answer }: QuestionSubject): boolean => answer === "intended";
const count = (value: number) => ({ type: "count" as const, value });

function useAnswer({ serviceId, finding }: QuestionProps): { command: Command; send: Send } {
  const command = useCommand();
  const send: Send = (subjects, answer) => command.run(() => call("intent_answer", { ...refOf(serviceId, finding), subjectKeys: subjects.map((one) => one.key), answer }));
  return { command, send };
}

interface AnswersProps { finding: Finding; label: string; id: string; /** Null where the subjects have different answers */ answer: Answer | null; isBusy: boolean; onAnswer: (answer: Answer | null) => void }

/** A second press takes the answer back. */
function Answers({ finding, label, id, answer, isBusy, onAnswer }: AnswersProps) {
  const { t } = useSpeech();
  const wordOf = (one: Answer): TextKey => (finding.question?.prompt.key === "question.public" && one === "intended" ? "answer.public_intended" : `answer.${one}`);
  return (
    <fieldset className="answers" aria-label={label}>
      {ANSWERS.map((one) => <button key={one} type="button" className="home-choice" data-focus={`answer ${id} ${one}`} aria-pressed={answer === one} aria-disabled={isBusy} onClick={() => onAnswer(answer === one ? null : one)}>{t(wordOf(one))}</button>)}
    </fieldset>
  );
}

/** What was answered as intended, with the way back. Subjects that were asked one by one are also taken back one by one (A-14). */
export function Intended({ serviceId, finding }: QuestionProps) {
  const { t } = useSpeech();
  const { command: { isBusy, error }, send } = useAnswer({ serviceId, finding });
  const done = finding.question?.subjects.filter(isIntended) ?? [];
  if (done.length === 0) return null;
  const undo = (subjects: QuestionSubject[], label?: string) =>
    <button type="button" className="home-quiet" aria-label={label && `${label}. ${t("action.undo")}`} aria-disabled={isBusy} onClick={() => send(subjects, null)}>{t("action.undo")}</button>;
  return (
    <div className="intended">
      <p>{t("question.answered", { count: count(done.length) })} {finding.question?.mode === "group" && undo(done)}</p>
      {finding.question?.mode === "each" && <ul>{done.map((one) => <li key={one.key}><code>{one.label}</code>{undo([one], one.label)}</li>)}</ul>}
      <Refused error={error} />
    </div>
  );
}

/** "Is this on purpose?" (A-14). Asked, never judged. The answer goes out as a command, and comes back with the next snapshot. */
export function Question({ serviceId, finding, isShort = false }: QuestionProps & { /** Beside the answer: only as many subjects as fit */ isShort?: boolean }) {
  const { t, say } = useSpeech();
  const { command: { isBusy, error }, send } = useAnswer({ serviceId, finding });
  const [turn, setTurn] = useState(0);
  const { question } = finding;
  const left = question?.subjects.filter((one) => !isIntended(one)) ?? [];
  if (!question || left.length === 0) return null;
  const prompt = say(question.prompt);
  const id = keyOf(finding);
  const isEach = question.mode === "each";
  const now = turn % left.length;
  const shown = isShort && left.length > ROOM ? [left[now]!] : left;
  const same = left.every((one) => one.answer === left[0]!.answer) ? left[0]!.answer : null;
  return (
    <div className="question" data-left={left.length}>
      <div className="asked">
        <strong>{prompt}</strong>
        {isEach && isShort && left.length > 1 && (
          <button type="button" className="home-quiet subject-turn" data-focus={`turn ${id}`} title={t("home.next_subject")} onClick={() => setTurn(now + 1)}>{t("home.subject_of", { count: count(left.length), index: count(now + 1) })}<Icon name="right" /></button>
        )}
      </div>
      {isEach && (
        <ul className="subjects">
          {shown.map((one) => (
            <li key={one.key} data-now={one === left[now]}><code>{one.label}</code><Answers finding={finding} id={one.key} label={`${one.label}. ${prompt}`} answer={one.answer} isBusy={isBusy} onAnswer={(answer) => send([one], answer)} /></li>
          ))}
        </ul>
      )}
      {!isEach && <p className="subject-names" title={left.map((one) => one.label).join(", ")}>{left.map((one) => one.label).join(", ")}</p>}
      {!isEach && <Answers finding={finding} id={id} label={prompt} answer={same} isBusy={isBusy} onAnswer={(answer) => send(left, answer)} />}
      <Refused error={error} />
      <p className="question-note">{t("ui.local_only")}{!isShort && isOfficial(finding) && ` ${t("ui.official_result")}`}</p>
    </div>
  );
}

import { ANSWERS, type Answer, type Finding, type QuestionSubject } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { isOfficial, refOf } from "./findings.ts";
import { Problem } from "./Problem.tsx";
import { type Command, useCommand } from "./useCommand.ts";

interface QuestionProps {
  serviceId: string;
  finding: Finding;
}

type Send = (subjects: QuestionSubject[], answer: Answer | null) => void;

const isIntended = ({ answer }: QuestionSubject): boolean => answer === "intended";

function useAnswer({ serviceId, finding }: QuestionProps): { command: Command; send: Send } {
  const command = useCommand();
  const send: Send = (subjects, answer) =>
    command.run(() => call("intent_answer", { ...refOf(serviceId, finding), subjectKeys: subjects.map((one) => one.key), answer }));
  return { command, send };
}

interface AnswersProps {
  label: string;
  /** 지금의 답. 대상마다 다르면 null */
  answer: Answer | null;
  isPublic: boolean;
  isBusy: boolean;
  onAnswer: (answer: Answer | null) => void;
}

/** 고른 답을 한 번 더 누르면 답을 거둔다. */
function Answers({ label, answer, isPublic, isBusy, onAnswer }: AnswersProps) {
  const { t } = useSpeech();
  const wordOf = (one: Answer): TextKey => (isPublic && one === "intended" ? "answer.public_intended" : `answer.${one}`);
  return (
    <fieldset className="lead-answers" aria-label={label}>
      {ANSWERS.map((one) => <button key={one} type="button" aria-pressed={answer === one} aria-disabled={isBusy} onClick={() => onAnswer(answer === one ? null : one)}>{t(wordOf(one))}</button>)}
    </fieldset>
  );
}

/** 의도했다고 답한 대상. 하나씩 묻는 문제는 되돌리는 것도 하나씩만 받는다(A-14). */
function Intended({ finding, isBusy, send }: { finding: Finding; isBusy: boolean; send: Send }) {
  const { t } = useSpeech();
  const done = finding.question?.subjects.filter(isIntended) ?? [];
  if (done.length === 0) return null;
  const undo = (subjects: QuestionSubject[], label?: string) =>
    <button type="button" className="lead-text-button" aria-label={label && `${label} ${t("action.undo")}`} aria-disabled={isBusy} onClick={() => send(subjects, null)}>{t("action.undo")}</button>;
  return (
    <div className="lead-note">
      <p>{t("question.answered", { count: { type: "count", value: done.length } })} {finding.question?.mode === "group" && undo(done)}</p>
      {finding.question?.mode === "each" && <ul className="lead-undo">{done.map((one) => <li key={one.key}><code>{one.label}</code>{undo([one], one.label)}</li>)}</ul>}
    </div>
  );
}

/** 접어 둔 일에서 답을 되돌리는 자리 */
export function IntendedAway(props: QuestionProps) {
  const { command, send } = useAnswer(props);
  return <><Intended finding={props.finding} isBusy={command.isBusy} send={send} /><Problem error={command.error} /></>;
}

/** "의도한 건가요?"(A-14). 답은 명령으로 보내고, 바뀐 모습은 다음 화면이 보여 준다. */
export function Question(props: QuestionProps) {
  const { t, say } = useSpeech();
  const { command: { isBusy, error }, send } = useAnswer(props);
  const { finding } = props;
  const { question } = finding;
  if (!question) return null;
  const left = question.subjects.filter((one) => !isIntended(one));
  const prompt = say(question.prompt);
  const isPublic = question.prompt.key === "question.public";
  const first = left[0]?.answer ?? null;
  return (
    <div className="lead-question">
      {left.length > 0 && <h3>{prompt}</h3>}
      {left.length > 0 && question.mode === "each" && (
        <ul className="lead-subjects">
          {left.map((one) => (
            <li key={one.key}>
              <code>{one.label}</code>
              <Answers label={`${one.label}. ${prompt}`} answer={one.answer} isPublic={isPublic} isBusy={isBusy} onAnswer={(answer) => send([one], answer)} />
            </li>
          ))}
        </ul>
      )}
      {left.length > 0 && question.mode === "group" && (
        <>
          <Answers label={prompt} answer={left.every((one) => one.answer === first) ? first : null} isPublic={isPublic} isBusy={isBusy} onAnswer={(answer) => send(left, answer)} />
          <details className="lead-list"><summary>{t("action.show_list")}</summary><ul>{left.map((one) => <li key={one.key}><code>{one.label}</code></li>)}</ul></details>
        </>
      )}
      <Problem error={error} />
      <Intended finding={finding} isBusy={isBusy} send={send} />
      <p className="lead-note">{t("ui.local_only")}{isOfficial(finding) && ` ${t("ui.official_result")}`}</p>
    </div>
  );
}

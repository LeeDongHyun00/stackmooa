import type { Answer, Finding, QuestionSubject } from "../../../docs/stage1/contracts/screen.ts";
import { call } from "../../ipc/client.ts";
import { refOf } from "../lead/findings.ts";
import { type Command, useCommand } from "../lead/useCommand.ts";
import { questionContent } from "../words/question.ts";
import type { Speech } from "../../i18n/texts.ts";

export interface Deeds {
  command: Command;
  /** To the question on the screen. Null takes the last answer back. */
  onAnswer: (finding: Finding, answer: Answer | null) => void;
  onDocs: (finding: Finding) => void;
}

/** Only sends commands. What has changed comes with the next picture. */
export function useDeeds(serviceId: string, speech: Speech): Deeds {
  const command = useCommand();
  const send = (finding: Finding, subjects: QuestionSubject[], answer: Answer | null): void => {
    if (subjects.length > 0) command.run(() => call("intent_answer", { ...refOf(serviceId, finding), subjectKeys: subjects.map((one) => one.key), answer }));
  };
  return {
    command,
    onAnswer: (finding, answer) => {
      const content = questionContent(finding, speech);
      if (content) send(finding, answer === null ? content.last : content.now, answer);
    },
    onDocs: ({ docs: [first] }) => { if (first) command.run(() => call("link_open", { url: first.url })); },
  };
}

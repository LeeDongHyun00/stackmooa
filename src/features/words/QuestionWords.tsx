import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { problemContent } from "../lead/answer.ts";
import { Level } from "./HomeWords.tsx";
import { questionContent } from "./question.ts";
import { Rows } from "./Rows.tsx";

/** "Is this on purpose?" (A-14). Asked, never judged. The answers stand in the bar. */
export function QuestionWords({ snapshot, finding }: { snapshot: HomeSnapshot; finding: Finding }) {
  const speech = useSpeech();
  const content = questionContent(finding, speech);
  if (!content) return null;
  return (
    <section className="nw-text">
      <Level problem={problemContent(snapshot, finding, speech)} />
      {/* The next question takes the place of this one, so it is read out. */}
      <div aria-live="polite">
        <h1 tabIndex={-1}>{content.title}</h1>
        {content.lead && <p className="nw-lead">{content.lead}</p>}
      </div>
      <Rows rows={content.rows} />
    </section>
  );
}

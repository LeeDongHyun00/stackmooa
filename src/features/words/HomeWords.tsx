import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { answerOf, type ProblemContent } from "../lead/answer.ts";
import { StateMark } from "../state/StateMark.tsx";
import { type Row, Rows } from "./Rows.tsx";

/** So many further problems have a row of their own. The others are counted. */
const MOST = 3;

/** How bad it is, and since when. Above every title that is about a problem. */
export const Level = ({ problem: { mark, tone, word, since } }: { problem: ProblemContent }) =>
  <p className="nw-level" data-tone={tone}><StateMark mark={mark} tone={tone} /><strong>{word}</strong><span>{since}</span></p>;

/** One trouble has one number with its period, and the value before it. */
function numberRow({ number }: ProblemContent): Row[] {
  if (!number) return [];
  const { label, value, compare, counts } = number;
  return [{ name: label, text: [value, counts, compare && `${compare.label} ${compare.value}`].filter(Boolean).join(" · ") }];
}

/** The answer of the screen, beside the map */
export function HomeWords({ snapshot }: { snapshot: HomeSnapshot }) {
  const speech = useSpeech();
  const { t } = speech;
  const { lead, others, title, second, works, mark } = answerOf(snapshot, speech);
  const further = others.slice(0, MOST).map((one): Row => ({ name: one.word, text: one.title }));
  const rows: Row[] = [
    ...(lead ? [...numberRow(lead), { name: t("ui.impact"), text: lead.harm }, ...lead.doubts.map((text) => ({ name: t("words.unsure"), text }))] : []),
    ...(works ? [{ name: t("words.works"), text: works }] : []),
    ...further,
  ];
  return (
    <section className="nw-text">
      {lead ? <Level problem={lead} /> : mark && <p className="nw-level"><StateMark mark={mark} /></p>}
      <h1 tabIndex={-1}>{title}</h1>
      {second.map((one) => <p key={one} className="nw-lead">{one}</p>)}
      {rows.length > 0 && <Rows rows={rows} />}
      {others.length > MOST && <p className="nw-soft">{t("home.more_problems", { count: { type: "count", value: others.length - MOST } })}</p>}
    </section>
  );
}

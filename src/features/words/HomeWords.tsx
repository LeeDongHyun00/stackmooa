import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { answerOf, type ProblemContent, worksOf } from "../lead/answer.ts";
import { StateMark } from "../state/StateMark.tsx";
import { readRow, calmRows, furtherRow, unreadRows } from "./facts.ts";
import { nowOf } from "./now.ts";
import { NumberNow } from "./NumberNow.tsx";
import { type Row, Rows } from "./Rows.tsx";

/** So many further problems have a row of their own. The others are counted. */
const MOST = 3;

/** How bad it is, and since when. Above every title that is about a problem. */
export const Level = ({ problem: { mark, tone, word, since } }: { problem: ProblemContent }) =>
  <p className="nw-level" data-tone={tone}><StateMark mark={mark} tone={tone} /><strong>{word}</strong><span>{since}</span></p>;

/** A number that can't be held against anything stands in a row. */
function numberRow({ number }: ProblemContent): Row[] {
  if (!number) return [];
  return [{ name: number.label, text: number.value }];
}

/** What the rows of unread places say better */
const IN_ROWS = new Set(["headline.partly_unread", "headline.partly_unread_more"]);

/** The answer of the screen, beside the map */
export function HomeWords({ snapshot, life }: { snapshot: HomeSnapshot; life: SignsOfLife | null }) {
  const speech = useSpeech();
  const { t } = speech;
  const { lead, others, title, second, mark } = answerOf(snapshot, speech);
  const { headline: { tone, detail } } = snapshot;
  const unread = unreadRows(snapshot, speech);
  const works = lead || unread.length > 0 ? worksOf(snapshot, speech) : null;
  const under = unread.length > 0 && detail && IN_ROWS.has(detail.key) ? [] : second;
  const now = lead && nowOf(snapshot, lead);
  const rows: Row[] = [
    ...(lead ? [{ name: t("ui.impact"), text: lead.harm }, ...(now ? [] : numberRow(lead)), ...lead.doubts.map((text) => ({ name: t("words.unsure"), text }))] : []),
    // What nobody knows comes before what is fine.
    ...unread,
    ...(works ? [{ name: t("words.works"), text: works }] : []),
    ...(unread.length > 0 ? readRow(snapshot, speech) : []),
    ...(tone === "calm" ? calmRows(snapshot, life, speech) : []),
    ...others.slice(0, MOST).map(furtherRow),
  ];
  return (
    <section className="nw-text">
      {lead ? <Level problem={lead} /> : mark && <p className="nw-level"><StateMark mark={mark} /></p>}
      <h1 tabIndex={-1}>{title}</h1>
      {under.map((one) => <p key={one} className="nw-lead">{one}</p>)}
      {now && lead && <NumberNow now={now} tone={lead.tone} />}
      {rows.length > 0 && <Rows rows={rows} />}
      {others.length > MOST && <p className="nw-soft">{t("home.more_problems", { count: { type: "count", value: others.length - MOST } })}</p>}
    </section>
  );
}

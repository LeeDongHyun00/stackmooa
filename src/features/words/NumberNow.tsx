import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import type { ProblemContent } from "../lead/answer.ts";
import type { HourBar, NowContent } from "./now.ts";

const [WIDTH, HEIGHT] = [4, 44];

/** So high at least: one failure among hundreds of requests must be seen. */
const LEAST = 4;
/** Read, and nobody came. What is not read yet stays empty. */
const QUIET = 1.5;

/** How high for the requests of a minute, red for what failed of them, grey for what nobody knows */
function Bars({ bars }: { bars: HourBar[] }) {
  const most = Math.max(1, ...bars.map((one) => one.requests));
  const high = (count: number): number => (count === 0 ? 0 : Math.max(LEAST, (count / most) * HEIGHT));
  const cell = (i: number, from: number, to: number, look: string) => <rect key={look} data-look={look} x={i * WIDTH + 0.6} y={HEIGHT - to} width={WIDTH - 1.2} height={to - from} />;
  const draw = ({ kind, requests, failed }: HourBar, i: number) => {
    if (kind === "later") return [];
    if (kind === "lost") return [cell(i, 0, LEAST, "lost")];
    if (kind === "unsure") return [cell(i, 0, high(requests), "unsure")];
    if (requests === 0) return [cell(i, 0, QUIET, "quiet")];
    const red = high(failed);
    const all = Math.min(HEIGHT, Math.max(high(requests), requests > failed ? red + LEAST : 0));
    return [...(all > red ? [cell(i, red, all, "fine")] : []), ...(red > 0 ? [cell(i, 0, red, "failed")] : [])];
  };
  return (
    <svg viewBox={`0 0 ${bars.length * WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
      {/* oxlint-disable-next-line react/no-array-index-key -- a cell is its place in the hour */}
      {bars.map((one, i) => <g key={i}>{draw(one, i)}</g>)}
    </svg>
  );
}

const number = (value: number): MessageParam => ({ type: "count", value });
const sum = (list: number[]): number => list.reduce((all, one) => all + one, 0);

/** The bars for ears: how many came and failed in what was read, and that something is missing if it is */
function hourWords(bars: HourBar[], { t }: Speech): string {
  const read = bars.filter((one) => one.kind === "read");
  const said = t("words.hour", { count: number(sum(read.map((one) => one.requests))), failed: number(sum(read.map((one) => one.failed))) });
  return read.length === bars.length ? said : `${said} ${t("words.hour_part")}`;
}

/** The one number at once: how much, what it was before, and how the last hour ran */
export function NumberNow({ now: { value, label, counts, before, bars }, tone }: { now: NowContent; tone: ProblemContent["tone"] }) {
  const speech = useSpeech();
  const { t } = speech;
  return (
    <div className="nw-now" data-tone={tone}>
      <b>{value}</b>
      <p>{[label, counts].filter(Boolean).join(" · ")}{before && <strong>{before}</strong>}</p>
      {bars && (
        <figure aria-label={hourWords(bars, speech)}>
          <Bars bars={bars} />
          <figcaption><span>{t("life.ago", { duration: { type: "duration", value: 3600 } })}</span><span className="nw-key">{t("home.failures")}</span><span>{t("ui.now")}</span></figcaption>
        </figure>
      )}
    </div>
  );
}

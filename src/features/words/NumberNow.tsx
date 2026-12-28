import { useSpeech } from "../../i18n/texts.ts";
import type { ProblemContent } from "../lead/answer.ts";
import type { HourBar, NowContent } from "./now.ts";

const [WIDTH, HEIGHT] = [4, 44];

/** How high for the requests of a minute, red for what failed of them */
function Bars({ bars }: { bars: HourBar[] }) {
  const most = Math.max(...bars.map((one) => one.requests));
  const high = (count: number): number => (count / most) * HEIGHT;
  const bar = (i: number, from: number, to: number, look?: string) => <rect data-look={look} x={i * WIDTH + 0.6} y={HEIGHT - to} width={WIDTH - 1.2} height={to - from} />;
  return (
    <svg viewBox={`0 0 ${bars.length * WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
      {bars.map(({ kind, requests, failed }, i) => (
        // oxlint-disable-next-line react/no-array-index-key -- a cell is its place in the hour
        <g key={i}>{kind === "lost" ? bar(i, 0, 3, "lost") : <>{requests > failed && bar(i, high(failed), high(requests))}{failed > 0 && bar(i, 0, high(failed), "failed")}</>}</g>
      ))}
    </svg>
  );
}

/** The one number at once: how much, what it was before, and how the last hour ran */
export function NumberNow({ now: { value, label, counts, before, bars }, tone }: { now: NowContent; tone: ProblemContent["tone"] }) {
  const { t } = useSpeech();
  return (
    <div className="nw-now" data-tone={tone}>
      <b>{value}</b>
      <p>{[label, counts].filter(Boolean).join(" · ")}{before && <strong>{before}</strong>}</p>
      {bars && (
        <figure aria-label={t("words.hour")}>
          <Bars bars={bars} />
          <figcaption><span>{t("life.ago", { duration: { type: "duration", value: 3600 } })}</span><span>{t("ui.now")}</span></figcaption>
        </figure>
      )}
    </div>
  );
}

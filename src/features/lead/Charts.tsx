import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import type { HourContent } from "./answer.ts";
import { minuteChart, sourcesOf } from "./chart.ts";
import { useDetails } from "./useDetails.ts";

const [WIDTH, HEIGHT, HEADROOM] = [240, 60, 6];

interface BarsProps {
  values: readonly (number | null)[];
  /** Part of `values`, on the same scale */
  failed?: readonly (number | null)[] | undefined;
  usual?: number | null;
  /** Where the dashed line of the deploy stands, from 0 to 1 */
  mark?: number | null;
  /** Height of the smallest bar. One failure must be seen, also in a low chart. */
  least?: number;
}

/** Bars on one scale. A minute that could not be read stays empty. */
export function Bars({ values, failed, usual = null, mark = null, least = 2 }: BarsProps) {
  const most = Math.max(1, usual ?? 0, ...[...values, ...(failed ?? [])].map((one) => one ?? 0));
  const step = WIDTH / values.length;
  const tall = (value: number): number => (value === 0 ? 0 : Math.max(least, (value / most) * HEIGHT));
  const bar = (value: number | null, i: number, kind: string) => (value ? <rect key={`${kind} ${i}`} data-bar={kind} x={i * step + step * 0.13} width={step * 0.74} y={HEIGHT - tall(value)} height={tall(value)} /> : null);
  return (
    <svg className="bars" viewBox={`0 ${-HEADROOM} ${WIDTH} ${HEIGHT + HEADROOM}`} preserveAspectRatio="none" aria-hidden="true">
      {values.map((one, i) => bar(one, i, "all"))}
      {failed?.map((one, i) => bar(one, i, "failed"))}
      {mark !== null && <path className="bars-line" d={`M${mark * WIDTH} ${-HEADROOM}V${HEIGHT}`} />}
      {usual !== null && <path className="bars-line" d={`M0 ${HEIGHT - (usual / most) * HEIGHT}H${WIDTH}`} />}
    </svg>
  );
}

/** Requests of one place in the last hour, and what is usual there */
export function HourChart({ hour: { line, values, usual, usualWord, from, to } }: { hour: HourContent }) {
  return (
    <span className="chart">
      <span className="chart-keys"><span className="chart-title">{line}</span>{usualWord && <span className="key-usual">{usualWord}</span>}</span>
      <Bars values={values} usual={usual} />
      <span className="chart-axis"><span>{from}</span><span>{to}</span></span>
    </span>
  );
}

interface MinuteBarsProps { serviceId: string; finding: Finding; snapshot: HomeSnapshot }

/** Requests and failures around the moment when the problem began. Shows nothing where there is no data. */
export function MinuteBars({ serviceId, finding, snapshot }: MinuteBarsProps) {
  const { t, show, nameOf } = useSpeech();
  const details = useDetails(serviceId, sourcesOf(finding).map((one) => one.target), snapshot.asOf);
  const chart = minuteChart(finding, details, snapshot);
  if (!chart) return null;
  const { target, bars, failure, usual, from, to, deployedAt } = chart;
  const minutes = Math.round((to - from) / 60_000);
  const valueAt = (pick: "count" | "failed") => Array.from({ length: minutes }, (_, i) => bars.find((one) => one.at === from + i * 60_000)?.[pick] ?? null);
  const timeOf = (at: number): string => show({ type: "time", value: new Date(at).toISOString() });
  const mark = deployedAt === null ? null : (deployedAt - from) / (to - from);
  const peak = { count: { type: "count", value: Math.max(...bars.map((one) => one.count)) } } as const;
  return (
    <div className="chart">
      <p className="chart-keys">
        <span className="chart-title">{nameOf(target)} · {t("home.peak_per_minute", peak)}</span>
        {failure ? <><span className="key-all">{t("home.requests")}</span><span className="key-failed">{t("home.failures")}</span></> : usual !== null && <span className="key-usual">{t("home.usual_per_minute", { count: { type: "count", value: Math.round(usual) } })}</span>}
      </p>
      <Bars values={valueAt("count")} failed={failure ? valueAt("failed") : undefined} usual={failure ? null : usual} mark={mark} />
      <p className="chart-axis"><span>{timeOf(from)}</span>{mark !== null && <b style={{ left: `${mark * 100}%` }}>{t("ui.deploy")}</b>}<span>{timeOf(to)}</span></p>
    </div>
  );
}

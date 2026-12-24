import { useEffect, useRef, useState } from "react";
import type { Finding, HomeSnapshot, TargetDetail, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";

const MINUTE = 60_000;
/** 문제가 시작되기 조금 전부터 보여 준다(분). 그래야 무엇이 달라졌는지 보인다. */
const SPAN = { least: 24, most: 64, before: 10 };
/** 읽은 값이 이보다 적으면 모양을 말할 수 없다. */
const LEAST_MINUTES = 8;
const [WIDTH, HEIGHT, TALLEST, STUB] = [400, 80, 78, 1.5];
const FAILURES = ["http.server_errors", "http.timeouts"] as const;
type Failure = (typeof FAILURES)[number];

export interface Source {
  target: string;
  /** 요청과 겹쳐 그릴 실패. 그곳의 실패를 근거로 들지 않은 문제는 null */
  failure: Failure | null;
}

export interface Bar {
  /** 그 1분이 시작된 때 */
  at: number;
  count: number;
  failed: number;
}

export interface Chart {
  bars: Bar[];
  failure: Failure | null;
  isEstimated: boolean;
  from: number;
  to: number;
  /** 마지막으로 배포가 연결된 때 */
  deployedAt: number | null;
}

/** 이 문제의 막대를 읽어 볼 곳들. 근거에 적힌 차례다. 실패는 그곳의 근거로 든 것만 겹쳐 그린다. */
export function sourcesOf({ evidence }: Pick<Finding, "evidence">): Source[] {
  const targets = [...new Set(evidence.flatMap(({ target }) => (target ? [target] : [])))];
  const failureAt = (target: string): Failure | null => FAILURES.find((failure) => evidence.some((one) => one.target === target && one.metric === failure)) ?? null;
  return targets.map((target) => ({ target, failure: failureAt(target) }));
}

/** 1분마다의 값. 읽지 못한 1분은 넣지 않는다. */
function minutesOf(trend: Trend): Map<number, number> {
  const start = Date.parse(trend.start);
  return new Map(trend.values.flatMap((value, i): [number, number][] => (value === null ? [] : [[start + i * MINUTE, value]])));
}

export function barsOf({ trends }: TargetDetail, { failure }: Source, finding: Finding, { asOf, timeline }: HomeSnapshot): Chart | null {
  const find = (metric: string): Trend | undefined => trends.find((one) => one.metric === metric && one.stepSec === 60);
  const requests = find("http.requests");
  const failures = failure ? find(failure) : undefined;
  if (!requests || (failure && !failures)) return null;
  const end = Date.parse(asOf);
  const minutes = Math.min(SPAN.most, Math.max(SPAN.least, (end - Date.parse(finding.startedAt)) / MINUTE + SPAN.before));
  const failed = failures && minutesOf(failures);
  // 실패를 읽지 못한 1분도 비운다. 요청만 그리면 실패가 없었던 것처럼 보인다.
  const bars = [...minutesOf(requests)]
    .filter(([at]) => at < end && at >= end - minutes * MINUTE && (!failed || failed.has(at)))
    .map(([at, count]) => ({ at, count, failed: Math.min(failed?.get(at) ?? 0, count) }));
  if (bars.length < LEAST_MINUTES) return null;
  const from = bars[0]!.at;
  const deployedAt = timeline.filter((one) => one.kind === "deployment.live").map((one) => Date.parse(one.at)).filter((at) => at > from && at <= end);
  return { bars, failure, isEstimated: [requests, failures].some((one) => one?.quality === "estimated"), from, to: end, deployedAt: deployedAt.length ? Math.max(...deployedAt) : null };
}

/** 근거의 곳들을 물어 온다. 새 화면이 오면 다시 묻고, 답이 올 때까지 앞의 것을 둔다. 답이 화면보다 늦어도 버리지 않고, 순서가 뒤바뀐 것만 버린다. */
function useDetails(serviceId: string, targets: string[], asOf: string): TargetDetail[] {
  const [details, setDetails] = useState<TargetDetail[]>([]);
  const asked = useRef(0);
  const shown = useRef(0);
  const wanted = JSON.stringify(targets);
  useEffect(() => {
    const places = JSON.parse(wanted) as string[];
    if (places.length === 0) return;
    const turn = ++asked.current;
    // 막대는 근거를 거드는 그림이다. 읽지 못한 곳은 건너뛰고, 숫자는 위에 그대로 있다.
    const ask = (target: string): Promise<TargetDetail | null> => call("target_detail", { serviceId, target }).catch(() => null);
    void Promise.all(places.map(ask)).then((replies) => {
      if (turn < shown.current) return;
      shown.current = turn;
      setDetails(replies.filter((one) => one !== null));
    });
  }, [serviceId, wanted, asOf]);
  return details;
}

/** 근거의 차례에서 1분마다의 값이 있는 첫 곳을 그린다. */
function firstChart(sources: Source[], details: TargetDetail[], finding: Finding, snapshot: HomeSnapshot): (Chart & { target: string }) | null {
  for (const source of sources) {
    const detail = details.find((one) => one.target === source.target);
    const chart = detail && barsOf(detail, source, finding, snapshot);
    if (chart) return { ...chart, target: source.target };
  }
  return null;
}

function Drawing({ chart: { bars, from, to, deployedAt } }: { chart: Chart }) {
  const x = (at: number): number => ((at - from) / (to - from)) * WIDTH;
  const top = Math.max(...bars.map((one) => one.count), 1);
  const height = (count: number): number => (count / top) * TALLEST;
  const space = bars.length > 40 ? 1 : 1.5;
  const width = x(from + MINUTE) - 2 * space;
  return (
    <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
      {bars.map(({ at, count, failed }) => {
        // 요청이 없던 1분은 바닥에 얇게 그려, 읽지 못해 빈 1분과 가른다.
        const [all, fail] = [Math.max(height(count), STUB), failed && Math.max(height(failed), STUB)];
        return (
          <g key={at}>
            <rect className="lead-bar-all" x={x(at) + space} y={HEIGHT - all} width={width} height={all} />
            {fail > 0 && <rect className="lead-bar-fail" x={x(at) + space} y={HEIGHT - fail} width={width} height={fail} />}
          </g>
        );
      })}
      {deployedAt !== null && <line x1={x(deployedAt)} x2={x(deployedAt)} y1={0} y2={HEIGHT} />}
    </svg>
  );
}

interface MinuteBarsProps {
  serviceId: string;
  finding: Finding;
  snapshot: HomeSnapshot;
}

/** 1분마다 온 요청과 실패. 언제부터 달라졌는지 보인다. 자료가 없으면 아무것도 그리지 않는다. */
export function MinuteBars({ serviceId, finding, snapshot }: MinuteBarsProps) {
  const { t, show, nameOf } = useSpeech();
  const sources = sourcesOf(finding);
  const details = useDetails(serviceId, sources.map((one) => one.target), snapshot.asOf);
  const chart = firstChart(sources, details, finding, snapshot);
  if (!chart) return null;
  const { target, failure, isEstimated, from, to, deployedAt } = chart;
  const timeOf = (at: number): string => show({ type: "time", value: new Date(at).toISOString() });
  const failureName: TextKey | null = failure && `metric.${failure}`;
  return (
    <figure className="lead-minutes">
      <figcaption className="small soft">
        <span><b>{nameOf(target)}</b> <span>{t("ui.chart_requests")}</span>{isEstimated && ` (${t("ui.estimated")})`}</span>
        {failureName && <span className="lead-legend">{t(failureName)}</span>}
      </figcaption>
      <Drawing chart={chart} />
      <div className="lead-axis small soft">
        <span>{timeOf(from)}</span>
        {deployedAt !== null && <b style={{ left: `${((deployedAt - from) / (to - from)) * 100}%` }}>{t("ui.deploy")}</b>}
        <span>{timeOf(to)}</span>
      </div>
    </figure>
  );
}

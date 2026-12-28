// 규칙과 상관없이 숫자에 보이는 그대로의 요청과 실패. 판단(engine.ts)과 화면의 글(verdict.ts, home.ts)이 함께 쓴다.

import type { Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { Caller } from "../../../docs/stage1/contracts/ingest.ts";
import { callerGroups } from "./map.ts";
import { readKnown, readMetric, readPart, readUntil, spanSeen, stepOf, targetsOf, type World } from "./world.ts";

const RECENT_SPANS_SEC = [300, 600];
const HOUR_SEC = 3600;
const FLAPPING_SEC = 600;
const ENDED_SPANS_SEC = [600, 1200, 1800, 2400];
/** in-1.site-down이 보는 구간과 같다. */
const PROBE_SEC = 120;
const CONTROL_SEC = 300;
/** 1시간에 이만큼도 안 오는 곳은 한 시간만 봐서는 실패가 끝났는지 알 수 없다. */
const FEW_AN_HOUR = 60;
export const LONG_SEC = 12 * HOUR_SEC;
/** 앞의 비율로 계속 실패했다면 이만큼은 더 봤어야 할 때까지 성공이 이어져야 끝난 것으로 본다. */
const MISSED_TO_END = 4;

export interface SeenInput { world: World; vocabulary: Vocabulary; now: number }

const requestsOf = (target: string) => ({ metric: "http.requests", target });

/** 최근 요청과 실패. 규칙이 있든 없든 보이는 그대로 센다. 자료가 늦게 오면 읽은 끝에서 거슬러 센다. */
export interface Seen { requests: number; serverErrors: number; clientErrors: number; /** Wrong passwords and the like. Only the sign-in service has them. */ failedSignIns: number }

/** The span to look at. Where a provider gives one value an hour, five minutes would hold none of it, and nothing would look like "no failures". */
function spanOf({ world, vocabulary, now }: SeenInput, target: string, windowSec: number): { from: number; end: number } {
  const end = readUntil(world, vocabulary, requestsOf(target), now);
  return { from: end - Math.max(windowSec, stepOf(world, vocabulary, requestsOf(target), now) ?? 0), end };
}

export function seen(input: SeenInput, target: string, windowSec: number): Seen {
  const { from, end } = spanOf(input, target, windowSec);
  const sum = (metric: string) => readKnown(input.world, input.vocabulary, { metric, target }, from, end).sum;
  return { requests: sum("http.requests"), serverErrors: sum("http.server_errors"), clientErrors: sum("http.client_errors"), failedSignIns: sum("auth.login_failures") };
}

/** The requests and server errors of some callers only. */
function seenFrom(input: SeenInput, target: string, callers: Caller[], windowSec: number): { requests: number; serverErrors: number } {
  const { from, end } = spanOf(input, target, windowSec);
  const sum = (metric: string) => callers.reduce((total, caller) => total + readPart(input.world, input.vocabulary, { metric, target, dims: { caller } }, from, end), 0);
  return { requests: sum("http.requests"), serverErrors: sum("http.server_errors") };
}

export const share = (part: number, whole: number): number => (whole > 0 ? part / whole : 0);

/** 5xx가 눈에 띄는가. 연결선을 물들이는 기준이고, 노드의 글도 이것을 따른다. 요청이 많은 곳의 한두 건은 넘어간다. */
export function looksBad(requests: number, serverErrors: number): boolean {
  const ratio = share(serverErrors, requests);
  return ratio >= 0.02 && (serverErrors >= 3 || ratio >= 0.2);
}

const badServer = ({ requests, serverErrors }: Seen): boolean => looksBad(requests, serverErrors);
const badClient = ({ requests, clientErrors }: Seen): boolean => clientErrors >= 5 && share(clientErrors, requests) >= 0.2;

/** failed: the server broke (500-599). refused: the place said no (400-499), which is an ordinary answer unless there are many. */
export type Trouble = "failed" | "refused";

/** 5xx나 4xx가 눈에 띄는가 */
export const troubleIn = (one: Seen): Trouble | null => (badServer(one) ? "failed" : badClient(one) ? "refused" : null);

/** The server's own failures say more than refusals. */
export const worstOf = (found: (Trouble | null)[]): Trouble | null => (found.includes("failed") ? "failed" : found.includes("refused") ? "refused" : null);

/**
 * 한 시간 안의 실패가 끝났는가. 최근 10~40분과 그 앞을 나눠, 앞의 비율로 계속 실패했을 때 봤어야 할 건수(λ)보다 3√λ 넘게 적으면 끝난 것으로 본다. 하나도 없으면 2√λ로 본다.
 * 아직 실패하고 있는데 우연히 그렇게 보일 확률은 한 번 볼 때 하나도 안 보이는 쪽이 2% 아래, 적게 보이는 쪽은 그보다 작다. 하나도 안 보여도 4건은 봤어야 할 때부터 믿는다.
 * "최근 10분에 실패가 없다"로 보면 요청이 적은 곳은 실패가 이어지는 동안에도 자꾸 끝난 것처럼 보인다.
 */
function hasEnded(input: SeenInput, target: string, hour: Seen, countOf: (one: Seen) => number): boolean {
  return ENDED_SPANS_SEC.some((windowSec) => {
    const recent = seen(input, target, windowSec);
    const before = share(countOf(hour) - countOf(recent), hour.requests - recent.requests);
    const expected = before * recent.requests;
    const found = countOf(recent);
    return expected > 0 && found <= expected - (found === 0 ? 2 : 3) * Math.sqrt(expected);
  });
}

/** 지금 실패하고 있는가. 최근 5분이나 10분에 눈에 띄거나, 한 시간의 실패가 아직 끝나지 않았으면 그렇다. */
export function troubleNow(input: SeenInput, target: string): Trouble | null {
  const hour = seen(input, target, HOUR_SEC);
  return worstOf([
    ...RECENT_SPANS_SEC.map((windowSec) => troubleIn(seen(input, target, windowSec))),
    badServer(hour) && !hasEnded(input, target, hour, (one) => one.serverErrors) ? "failed" : null,
    badClient(hour) && !hasEnded(input, target, hour, (one) => one.clientErrors) ? "refused" : null,
  ]);
}

export const isFailingNow = (input: SeenInput, target: string): boolean => troubleNow(input, target) !== null;

/**
 * 요청이 적은 곳의 5xx가 아직 이어지고 있을지 모르는가. 12시간을 거슬러, 처음 실패부터 마지막 실패까지의 비율이 눈에 띄는지 본다.
 * 시간당 4건 가운데 20%가 실패하면 한 시간에 하나도 안 보일 때가 절반 가까이 된다. 그때마다 "괜찮아요"라고 하지 않으려는 것이다.
 */
export function mayStillFail(input: SeenInput, target: string): boolean {
  if (seen(input, target, HOUR_SEC).requests >= FEW_AN_HOUR) return false;
  const { world, vocabulary, now } = input;
  const end = readUntil(world, vocabulary, requestsOf(target), now);
  const failures = { metric: "http.server_errors", target };
  const span = spanSeen(world, vocabulary, failures, end - LONG_SEC, end);
  if (!span) return false;
  const failed = readKnown(world, vocabulary, failures, span.from, span.to).sum;
  const ratio = share(failed, readKnown(world, vocabulary, requestsOf(target), span.from, span.to).sum);
  const isPlain = (failed >= 3 && ratio >= 0.05) || (failed >= 2 && ratio >= 0.2);
  return isPlain && ratio * readKnown(world, vocabulary, requestsOf(target), span.to, end).sum < MISSED_TO_END;
}

/** 요청이 몇 건뿐이라도 모두 4xx인가. 한 건은 잘못 들어온 요청일 수 있어 넘어간다. */
export const allRejected = ({ requests, clientErrors }: Seen): boolean => requests >= 2 && clientErrors === requests;

/** Do the requests of one kind of caller fail? Among many good requests of the others this does not show in the place's own total. */
export function hasFailingCaller(input: SeenInput, target: string, windowSec: number): boolean {
  const { nodes } = input.world.topology;
  const to = nodes.find((node) => node.id === target);
  return to !== undefined && callerGroups(nodes, to).some((callers) => {
    const { requests, serverErrors } = seenFrom(input, target, callers, windowSec);
    return looksBad(requests, serverErrors);
  });
}

const probe = (input: SeenInput, metric: string, target: string, agg: "max" | "min" | "avg" | "last", windowSec: number) =>
  readMetric(input.world, input.vocabulary, { metric, target }, { agg, windowSec, offsetSec: 0, now: input.now });

/** 이 PC의 인터넷이 끊겼는가. 이때 열리지 않는 것은 사이트 탓이 아니다. 막 돌아왔어도 in-1.site-down의 online처럼 2분은 사이트 탓을 하지 않는다. */
export function isOffline(input: SeenInput): boolean {
  return targetsOf(input.world, "client").some((client) => {
    if (probe(input, "probe.control_ok", client, "last", CONTROL_SEC) === 0) return true;
    // 확인용 접속은 사이트가 안 열릴 때만 한다. 2분 안에 잰 것이 있을 때만 앞의 값까지 본다.
    return probe(input, "probe.control_ok", client, "last", PROBE_SEC) === 1 && probe(input, "probe.control_ok", client, "min", PROBE_SEC) === 0;
  });
}

/** 앱이 직접 연 첫 화면이나 헬스 주소가 이어서 실패하는가. 그 규칙을 껐어도 괜찮다고 하지 않으려고 본다. */
export function probeTrouble(input: SeenInput, target: string): "site" | "health" | null {
  if (isOffline(input)) return null;
  if (keepsFailing(input, "probe.ok", target)) return "site";
  return keepsFailing(input, "probe.health_ok", target) ? "health" : null;
}

/** 이어서 실패하거나, 10분 동안 열에 셋 이상 실패했는가. 되다 안 되다 하는 것도 괜찮은 것이 아니다. */
function keepsFailing(input: SeenInput, metric: string, target: string): boolean {
  if (probe(input, metric, target, "max", PROBE_SEC) === 0) return true;
  const opened = probe(input, metric, target, "avg", FLAPPING_SEC);
  return typeof opened === "number" && opened <= 0.7;
}

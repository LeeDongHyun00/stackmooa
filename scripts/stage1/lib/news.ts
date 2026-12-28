// Good news for a few minutes: a problem that is over, and a deployment after which things go on as before.
// Neither is said while a problem is open or a place can't be read. Its meaning stands in docs/stage1/02-data-format.md, chapter 6.

import type { Aggregation } from "../../../docs/stage1/contracts/rules.ts";
import type { Finding, Headline } from "../../../docs/stage1/contracts/screen.ts";
import { share } from "./seen.ts";
import type { VerdictInput } from "./verdict.ts";
import { readMetric, readUntil, seconds } from "./world.ts";

const HOUR = 3600;
/** So long is something news */
export const NEWS_SEC = 600;
/** Sooner after a deployment nothing can be said. */
const SOONEST_SEC = 180;
/** A log may be this late. If more of the time since the deployment was not read, nobody knows how it goes on. */
const LATEST_SEC = 240;
/** So many requests should have come since the deployment at the rate before it. With fewer, one failure in twenty would not show. */
const ENOUGH = 20;
/** More or fewer requests than this, or answers this much slower, are not "as before". */
const TIMES_REQUESTS = 2;
const TIMES_SLOWER = 1.5;
/** Refused requests are ordinary answers, and their share moves a little by itself. */
const MORE_REFUSED = 0.05;

type Compared = "same" | "different" | "not_counted";

/** Was this place counted before and after the deployment, and does it go on as before? */
function compare(input: VerdictInput, target: string, at: number): Compared {
  const { world, vocabulary, now } = input;
  const read = (metric: string, side: "before" | "after", agg: Aggregation = "sum", dims?: Record<string, string>): number | undefined => {
    const value = readMetric(world, vocabulary, { metric, target, dims }, { agg, windowSec: HOUR, offsetSec: 0, now, split: { at, side } });
    return typeof value === "number" ? value : undefined;
  };
  const [before, after] = [read("http.requests", "before"), read("http.requests", "after")];
  const [failed, failedBefore] = [read("http.server_errors", "after"), read("http.server_errors", "before")];
  if (failed && !(failedBefore !== undefined && before && after && share(failed, after) <= share(failedBefore, before))) return "different";
  // Hardly anything came here before, so there is nothing to compare with.
  const readTo = readUntil(world, vocabulary, { metric: "http.requests", target }, now);
  const sinceSec = readTo - at;
  const expected = ((before ?? 0) / HOUR) * sinceSec;
  if (before === undefined || expected < ENOUGH) return "not_counted";
  if (after === undefined || failed === undefined || sinceSec < SOONEST_SEC || now - readTo >= LATEST_SEC) return "different";
  if (after > expected * TIMES_REQUESTS || after * TIMES_REQUESTS < expected) return "different";
  const [refused, refusedBefore] = [read("http.client_errors", "after"), read("http.client_errors", "before")];
  if (refused !== undefined && refusedBefore !== undefined && share(refused, after) > share(refusedBefore, before) + MORE_REFUSED) return "different";
  const [slow, slowBefore] = [read("http.latency_ms", "after", "avg", { stat: "p95" }), read("http.latency_ms", "before", "avg", { stat: "p95" })];
  return slow !== undefined && slowBefore !== undefined && slow > slowBefore * TIMES_SLOWER ? "different" : "same";
}

/** At how many places requests are counted that go on as before the deployment. 0 if that can't be said of all of them. */
export function sameAsBefore(input: VerdictInput, at: number): number {
  const { on } = input.vocabulary.metrics.find((one) => one.name === "http.requests")!;
  const places = input.world.topology.nodes.filter((node) => node.presence === "present" && on.includes(node.kind));
  const compared = places.map((node) => compare(input, node.id, at));
  return compared.includes("different") ? 0 : compared.filter((one) => one === "same").length;
}

/** The problem that ended last, if that was seen and is still news. Without a sentence that it is over nobody saw it end. */
export function justOver(findings: Finding[], now: number): Finding | null {
  const over = findings.filter((one) => one.status === "resolved" && one.recovery && one.resolvedAt && now - seconds(one.resolvedAt) < NEWS_SEC
    && (one.nature === "incident" || one.severity === "critical"));
  return over.toSorted((a, b) => seconds(b.resolvedAt!) - seconds(a.resolvedAt!))[0] ?? null;
}

export function overHeadline({ id, startedAt, beganAt, resolvedAt, recovery }: Finding): Headline {
  const lasted = seconds(resolvedAt!) - seconds(beganAt ?? startedAt);
  return {
    tone: "change", message: { key: "headline.over", params: { duration: { type: "duration", value: lasted } } },
    detail: { key: "headline.over_what", params: { what: { type: "message", value: recovery! } } }, link: { kind: "finding", id, openedAt: startedAt },
  };
}

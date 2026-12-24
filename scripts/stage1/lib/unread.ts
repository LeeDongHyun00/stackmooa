// Time nobody was watching. A sum over an hour that was only partly read must not speak for the whole hour,
// and the timeline must show when a place could not be read. The meaning is in docs/stage1/02-data-format.md chapter 6.

import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { MetricSeries } from "../../../docs/stage1/contracts/ingest.ts";
import type { TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { unreadable, type VerdictInput } from "./verdict.ts";
import { readUntil, seconds, type World } from "./world.ts";

const HOUR = 3600;
const DAY = 86400;
/** Shorter holes are one late or missed reading, not a time worth telling about. */
export const MIN_UNREAD_SEC = 180;
/** Places that stopped and came back this close together belong to the same outage. */
const SAME_TIME_SEC = 120;
/** The one metric that shows whether a place was being watched. */
const WATCHED: Record<string, string> = {
  "vercel.site": "probe.ok", "vercel.functions": "http.requests", "supabase.data_api": "http.requests", "supabase.auth": "http.requests",
  "supabase.storage": "http.requests", "supabase.edge_functions": "http.requests", "supabase.database": "db.connection_ratio",
};

type ReadInput = Pick<VerdictInput, "world" | "vocabulary" | "now">;
interface Span { from: number; to: number }

function merged(spans: Span[]): Span[] {
  return spans.toSorted((a, b) => a.from - b.from).reduce<Span[]>((done, span) => {
    const last = done.at(-1);
    return last && span.from <= last.to ? [...done.slice(0, -1), { from: last.from, to: Math.max(last.to, span.to) }] : [...done, span];
  }, []);
}

/** Runs of cells with a value. One run per series piece first, so a long series does not become thousands of spans. */
function runsOf({ start, stepSec, values }: MetricSeries, isCount: boolean): Span[] {
  const first = seconds(start) - (isCount ? 0 : stepSec);
  const isEdge = (i: number, side: -1 | 1): boolean => values[i] !== null && (values[i + side] ?? null) === null;
  const starts = values.flatMap((_, i) => (isEdge(i, -1) ? [first + i * stepSec] : []));
  const ends = values.flatMap((_, i) => (isEdge(i, 1) ? [first + (i + 1) * stepSec] : []));
  return starts.map((from, i) => ({ from, to: ends[i]! }));
}

/** The same series are asked for every minute. A change of data makes a new array, which starts afresh. */
const remembered = new WeakMap<MetricSeries[], Map<string, Span[]>>();

function readSpans({ world, vocabulary }: ReadInput, metric: string, target: string): Span[] {
  const mine = remembered.get(world.series) ?? new Map<string, Span[]>();
  remembered.set(world.series, mine);
  const key = `${metric}|${target}`;
  const found = mine.get(key);
  if (found) return found;
  const { kind, splits = [] } = vocabulary.metrics.find((one) => one.name === metric)!;
  const speaksForAll = ({ dims = {} }: MetricSeries): boolean => (kind === "count" ? !Object.keys(dims).length : splits.every((name) => dims[name] === undefined));
  const spans = merged(world.series.filter((one) => one.metric === metric && one.target === target && speaksForAll(one)).flatMap((one) => runsOf(one, kind === "count")));
  mine.set(key, spans);
  return spans;
}

const lengthIn = (spans: Span[], { from, to }: Span): number => spans.reduce((total, one) => total + Math.max(0, Math.min(one.to, to) - Math.max(one.from, from)), 0);

/** How much of the last hour was read, counted back from the newest value. isPart: too little to say "in the last hour". */
export function lastHour(input: ReadInput, metric: string, target: string): { readSec: number; isPart: boolean } {
  const to = readUntil(input.world, input.vocabulary, { metric, target }, input.now);
  const readSec = lengthIn(readSpans(input, metric, target), { from: to - HOUR, to });
  return { readSec: Math.round(readSec / 60) * 60, isPart: HOUR - readSec >= MIN_UNREAD_SEC };
}

// ── Times a place could not be read ─────────────────────────────────

/** to is null while the place still cannot be read. */
export interface Unread { target: string; from: number; to: number | null }

/** Holes between two readings. Time before the first reading is not a hole: the app was not watching yet. */
function holesOf(input: VerdictInput, { id, kind }: World["topology"]["nodes"][number]): Unread[] {
  const { now } = input;
  const spans = readSpans(input, WATCHED[kind]!, id).filter((one) => one.from < now).map((one) => ({ from: one.from, to: Math.min(one.to, now) }));
  const between = spans.slice(1).map((next, i): Unread => ({ target: id, from: spans[i]!.to, to: next.from }));
  const last = spans.at(-1);
  // A late log is not an outage. Only an item that says it cannot be read leaves an open end.
  const open: Unread[] = last && last.to < now && unreadable(input, id, kind) ? [{ target: id, from: last.to, to: null }] : [];
  return [...between, ...open].filter((one) => (one.to ?? now) - one.from >= MIN_UNREAD_SEC && (one.to ?? now) > now - DAY);
}

export function unreadTimes(input: VerdictInput): Unread[] {
  return input.world.topology.nodes.filter((node) => node.presence !== "absent" && WATCHED[node.kind]).flatMap((node) => holesOf(input, node));
}

const duration = (value: number) => ({ type: "duration" as const, value });

/** The second line of the headline: some place was not watched for part of the last hour. */
export function partlyUnread(input: VerdictInput): Message | null {
  const { now } = input;
  const spans = merged(unreadTimes(input).map(({ from, to }) => ({ from, to: to ?? now })));
  const sec = lengthIn(spans, { from: now - HOUR, to: now });
  return sec >= MIN_UNREAD_SEC ? { key: "headline.part_unread", params: { duration: duration(sec) } } : null;
}

const iso = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

function messageFor(places: Unread[], sec: number, isOver: boolean): Message {
  const what = places.length > 1 ? { count: { type: "count" as const, value: places.length } } : { node: { type: "node" as const, value: places[0]!.target } };
  const key = `event.unread${isOver ? "" : "_now"}${places.length > 1 ? "_many" : ""}`;
  return { key, params: isOver ? { duration: duration(sec), ...what } : what };
}

/** One line per outage. Time already told by a gap event (app closed, log connection lost) is left out. */
export function unreadEntries(input: VerdictInput): TimelineEntry[] {
  const told = input.world.events.filter((event) => event.kind === "monitor.gap" || event.kind === "stream.gap");
  const isTold = ({ target, from, to }: Unread): boolean => told.some((event) =>
    (event.kind === "monitor.gap" || event.target === target) && seconds(event.at) <= from + SAME_TIME_SEC
    && (event.endAt === null || (to !== null && to <= seconds(event.endAt) + SAME_TIME_SEC)));
  const isSame = (a: Unread, b: Unread): boolean =>
    Math.abs(a.from - b.from) <= SAME_TIME_SEC && (a.to === null ? b.to === null : b.to !== null && Math.abs(a.to - b.to) <= SAME_TIME_SEC);
  const outages = unreadTimes(input).filter((one) => !isTold(one)).reduce<Unread[][]>((all, one) => {
    const at = all.findIndex((places) => isSame(places[0]!, one));
    return at < 0 ? [...all, [one]] : all.map((places, i) => (i === at ? [...places, one] : places));
  }, []);
  return outages.map((places): TimelineEntry => {
    const { target } = places[0]!;
    const from = Math.min(...places.map((one) => one.from));
    const to = places[0]!.to === null ? null : Math.max(...places.map((one) => one.to!));
    return {
      id: `unread:${target}@${iso(from)}`, kind: "stream.gap", at: iso(from), endAt: to === null ? null : iso(to), target, severity: "info",
      message: messageFor(places, (to ?? input.now) - from, to !== null), findingId: null, openedAt: null,
    };
  });
}

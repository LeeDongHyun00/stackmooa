// Time nobody was watching. A sum over an hour that was only partly read must not speak for the whole hour,
// and the timeline must show when a place could not be read. The meaning is in docs/stage1/02-data-format.md chapter 6.

import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { MetricSeries } from "../../../docs/stage1/contracts/ingest.ts";
import type { TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { unreadable, type VerdictInput } from "./verdict.ts";
import { readKnown, readUntil, seconds, whyNoMetric, type World } from "./world.ts";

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

/** A series that is the whole of its metric, not a part split off by a label. */
function speaksForAll({ vocabulary }: ReadInput, { metric, dims = {} }: MetricSeries): boolean {
  const { kind, splits = [] } = vocabulary.metrics.find((one) => one.name === metric)!;
  return kind === "count" ? !Object.keys(dims).length : splits.every((name) => dims[name] === undefined);
}

function readSpans(input: ReadInput, metric: string, target: string, longest = Infinity): Span[] {
  const { world, vocabulary } = input;
  const mine = remembered.get(world.series) ?? new Map<string, Span[]>();
  remembered.set(world.series, mine);
  const key = `${metric}|${target}|${longest}`;
  const found = mine.get(key);
  if (found) return found;
  const { kind } = vocabulary.metrics.find((one) => one.name === metric)!;
  const spans = merged(world.series.filter((one) => one.metric === metric && one.target === target && one.stepSec <= longest && speaksForAll(input, one)).flatMap((one) => runsOf(one, kind === "count")));
  mine.set(key, spans);
  return spans;
}

/** Up to when the newest cell that is over by now was read. A cell that is not over yet has no value in the app. -Infinity if there is none. */
export function readUpTo(input: ReadInput, metric: string, target: string): number {
  const { world, vocabulary, now } = input;
  const isCount = vocabulary.metrics.find((one) => one.name === metric)!.kind === "count";
  const ends = world.series.filter((one) => one.metric === metric && one.target === target && speaksForAll(input, one)).map(({ start, stepSec, values }) => {
    const first = seconds(start) + (isCount ? stepSec : 0);
    let last = Math.min(values.length - 1, Math.floor((now - first) / stepSec));
    while (last >= 0 && values[last] === null) last -= 1;
    return last < 0 ? -Infinity : first + last * stepSec;
  });
  return Math.max(-Infinity, ...ends);
}

const lengthIn = (spans: Span[], { from, to }: Span): number => spans.reduce((total, one) => total + Math.max(0, Math.min(one.to, to) - Math.max(one.from, from)), 0);

/** At the edge of the hour a cell up to this long may be cut: a few minutes of a sum are not worth telling about. */
const CUT_SEC = 300;

/** The time a sum over a span was made of. A longer cell that sticks out is not in the sum, so it was not read either. */
const readIn = (input: ReadInput, metric: string, target: string, span: Span): number => Math.max(
  readKnown(input.world, input.vocabulary, { metric, target }, span.from, span.to).knownSec,
  // A minute that is not over yet was not read, though its value stands here already.
  lengthIn(readSpans(input, metric, target, CUT_SEC), { from: span.from, to: Math.min(span.to, readUpTo(input, metric, target)) }),
);

/** How much of the last hour was read, counted back from the newest value. isPart: too little to say "in the last hour". */
export function lastHour(input: ReadInput, metric: string, target: string): { readSec: number; isPart: boolean } {
  const to = readUntil(input.world, input.vocabulary, { metric, target }, input.now);
  const readSec = readIn(input, metric, target, { from: to - HOUR, to });
  return { readSec: Math.round(readSec / 60) * 60, isPart: HOUR - readSec >= MIN_UNREAD_SEC };
}

/** The requests of the last hour were read but not their failures, for example because those come as one value an hour. No failure to be seen then means nothing. */
export function missesFailures(input: ReadInput, target: string): boolean {
  const { world, vocabulary, now } = input;
  if (whyNoMetric(world, vocabulary, { metric: "http.server_errors", target }, now) === "not_checked_yet") return false;
  const to = readUntil(world, vocabulary, { metric: "http.requests", target }, now);
  const span = { from: to - HOUR, to };
  return readIn(input, "http.requests", target, span) - readIn(input, "http.server_errors", target, span) >= MIN_UNREAD_SEC;
}

// ── Times a place could not be read ─────────────────────────────────

/** to is null while the place still cannot be read. */
export interface Unread { target: string; from: number; to: number | null }

/** Holes between two readings. Time before the first reading is not a hole: the app was not watching yet. */
function holesOf(input: VerdictInput, { id, kind }: World["topology"]["nodes"][number]): Unread[] {
  const { now } = input;
  const end = readUpTo(input, WATCHED[kind]!, id);
  const spans = readSpans(input, WATCHED[kind]!, id).filter((one) => one.from < end).map((one) => ({ from: one.from, to: Math.min(one.to, end) }));
  const between = spans.slice(1).map((next, i): Unread => ({ target: id, from: spans[i]!.to, to: next.from }));
  const last = spans.at(-1);
  // A late log is not an outage. Only an item that says it cannot be read leaves an open end.
  const open: Unread[] = last && last.to < now && unreadable(input, id, kind) ? [{ target: id, from: last.to, to: null }] : [];
  return [...between, ...open].filter((one) => (one.to ?? now) - one.from >= MIN_UNREAD_SEC && (one.to ?? now) > now - DAY);
}

export function unreadTimes(input: VerdictInput): Unread[] {
  return input.world.topology.nodes.filter((node) => node.presence === "present" && WATCHED[node.kind]).flatMap((node) => holesOf(input, node));
}

/**
 * Logs can be read again later, and then the data no longer shows that anything was missing. The app keeps what it said at the time,
 * so the timeline can tell what was filled in afterwards. That includes an outage first seen when it was over. Call after every tick.
 *
 * With a clock that was set back, an outage can begin later than now. It stays as it is until the clock gets there: nothing ends before it begins.
 */
export function rememberUnread(outages: Unread[], input: VerdictInput): Unread[] {
  const found = unreadTimes(input);
  const open = found.filter((one) => one.to === null);
  const past = outages.filter((one) => (one.to ?? input.now) > input.now - DAY && !open.some(({ target, from }) => target === one.target && (one.to === null || from === one.from)));
  const kept = past.map((one) => (one.from < input.now ? { ...one, to: one.to ?? input.now } : one)).filter((one) => one.to === null || one.to - one.from >= MIN_UNREAD_SEC);
  const isKnown = (hole: Unread): boolean => kept.some((one) => one.to !== null && one.target === hole.target && hole.from < one.to && (hole.to ?? input.now) > one.from);
  return [...kept, ...found.filter((one) => one.to === null || !isKnown(one))];
}

/** The time the place could not be read has values now. */
function isReadBack(input: VerdictInput, { target, from, to }: Unread): boolean {
  const node = input.world.topology.nodes.find((one) => one.id === target);
  if (!node || to === null || !WATCHED[node.kind]) return false;
  return to - from - lengthIn(readSpans(input, WATCHED[node.kind]!, target), { from, to }) < MIN_UNREAD_SEC;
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

/** Two entries can count places at the same time. Where all of them belong to one project the entry names it, so nobody has to guess which ones. */
function placesIn({ world }: ReadInput, places: Unread[]): { ending: string; params: NonNullable<Message["params"]> } {
  if (places.length === 1) return { ending: "", params: { node: { type: "node", value: places[0]!.target } } };
  const count = { type: "count" as const, value: places.length };
  const [group, ...others] = new Set(places.map(({ target }) => world.topology.nodes.find((node) => node.id === target)?.groupId ?? null));
  return group && !others.length ? { ending: "_many_in", params: { group: { type: "node", value: group }, count } } : { ending: "_many", params: { count } };
}

function messageFor(input: ReadInput, places: Unread[], sec: number, isOver: boolean, filled = 0): Message {
  const { ending, params: what } = placesIn(input, places);
  const key = `event.unread${isOver ? "" : "_now"}${ending}`;
  if (!isOver) return { key, params: what };
  return filled ? { key: `${key}_rest_filled`, params: { duration: duration(sec), ...what, filled: { type: "count", value: filled } } } : { key, params: { duration: duration(sec), ...what } };
}

/** One line per outage. Time already told by a gap event (app closed, log connection lost) is left out. */
export function unreadEntries(input: VerdictInput, outages: Unread[] = []): TimelineEntry[] {
  const told = input.world.events.filter((event) => event.kind === "monitor.gap" || event.kind === "stream.gap");
  const isTold = ({ target, from, to }: Unread): boolean => told.some((event) =>
    (event.kind === "monitor.gap" || event.target === target) && seconds(event.at) <= from + SAME_TIME_SEC
    && (event.endAt === null || (to !== null && to <= seconds(event.endAt) + SAME_TIME_SEC)));
  const isSame = (a: Unread, b: Unread): boolean =>
    Math.abs(a.from - b.from) <= SAME_TIME_SEC && (a.to === null ? b.to === null : b.to !== null && Math.abs(a.to - b.to) <= SAME_TIME_SEC);
  const found = unreadTimes(input);
  const onMap = new Set(input.world.topology.nodes.filter((one) => one.presence === "present").map((one) => one.id));
  const overlaps = (hole: Unread, one: Unread): boolean => hole.target === one.target && hole.from < one.to! && (hole.to ?? input.now) > one.from;
  const ended = outages.filter((one) => one.to !== null && one.from < input.now && onMap.has(one.target) && !isTold(one) && !found.some((hole) => overlaps(hole, one)));
  const filled = ended.filter((one) => isReadBack(input, one));
  // It answers again but no value has come yet, so the data shows no hole between two readings.
  const groups = [...found, ...ended.filter((one) => !isReadBack(input, one))].filter((one) => !isTold(one)).reduce<Unread[][]>((all, one) => {
    const at = all.findIndex((places) => isSame(places[0]!, one));
    return at < 0 ? [...all, [one]] : all.map((places, i) => (i === at ? [...places, one] : places));
  }, []);
  // The app notices the end later than the data shows it, so the start decides what belongs together. Each filled place is told once.
  const startsWith = (one: Unread, [first]: Unread[]): boolean => first!.to !== null && Math.abs(first!.from - one.from) <= SAME_TIME_SEC;
  const filledWith = (places: Unread[]): Unread[] => filled.filter((one) => groups.find((group) => startsWith(one, group)) === places);
  // Places that were all filled in keep a line too. A line that was shown does not vanish.
  const alone = filled.filter((one) => !groups.some((places) => filledWith(places).includes(one))).reduce<Unread[][]>((all, one) => {
    const at = all.findIndex((places) => isSame(places[0]!, one));
    return at < 0 ? [...all, [one]] : all.map((places, i) => (i === at ? [...places, one] : places));
  }, []);
  return [...groups.map((places): TimelineEntry => {
    const { target } = places[0]!;
    const from = Math.min(...places.map((one) => one.from));
    const to = places[0]!.to === null ? null : Math.max(...places.map((one) => one.to!));
    return {
      id: `unread:${target}@${iso(from)}`, kind: "stream.gap", at: iso(from), endAt: to === null ? null : iso(to), target, severity: "info",
      message: messageFor(input, places, (to ?? input.now) - from, to !== null, filledWith(places).length), findingId: null, openedAt: null,
    };
  }), ...alone.map((places): TimelineEntry => {
    const { target } = places[0]!;
    const [from, to] = [Math.min(...places.map((one) => one.from)), Math.max(...places.map((one) => one.to!))];
    const { ending, params } = placesIn(input, places);
    const message: Message = { key: `event.unread_filled${ending}`, params };
    return { id: `unread:${target}@${iso(from)}`, kind: "stream.gap", at: iso(from), endAt: iso(to), target, severity: "info", message, findingId: null, openedAt: null };
  })];
}

// The answer to "is my service all right?": which sentence, which mark, which facts beside it. Knows nothing about looks.

import type { Message, MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Evidence, Finding, HomeSnapshot, PlaceHour, Tone } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { isBlind } from "../flow/roads.ts";
import type { MarkKind, MarkTone } from "../state/placeState.ts";
import { sortFindings } from "./findings.ts";

const TEXTS: ReadonlySet<string> = new Set(["supabase.auth", "supabase.data_api", "supabase.storage", "vercel.functions"]);
const count = (value: number): MessageParam => ({ type: "count", value });
const time = (value: string): MessageParam => ({ type: "time", value });

export interface ProblemContent {
  finding: Finding;
  mark: MarkKind;
  tone: MarkTone;
  word: string;
  since: string;
  /** What is not certain: the cause, or whether it still goes on */
  doubts: string[];
  title: string;
  /** How much: the counts of the problem */
  much: string | null;
  /** What may not work */
  harm: string;
  number: NumberContent | null;
}

export interface NumberContent { label: string; value: string; compare: { label: string; value: string } | null; counts: string | null }

const withPeriod = ({ t, say }: Speech, { label, windowSec }: Pick<Evidence, "label" | "windowSec">): string =>
  windowSec === null ? say(label) : `${say(label)} · ${t("card.over", { duration: { type: "duration", value: windowSec } })}`;

/** "Before the deploy" says when that was: the chart that shows it does not always have room. */
function compareLabel({ timeline }: HomeSnapshot, { relatedEventIds }: Finding, label: Message, { t, say }: Speech): string {
  const deploy = label.key === "evidence.before_deploy" ? timeline.find((one) => one.kind === "deployment.live" && relatedEventIds.includes(one.id)) : undefined;
  return deploy ? t("home.before_deploy", { time: time(deploy.at) }) : say(label);
}

export function numberOf(snapshot: HomeSnapshot, finding: Finding, speech: Speech): NumberContent | null {
  const main = finding.evidence[0];
  if (!main) return null;
  const { compare, counts } = main;
  return {
    label: withPeriod(speech, main),
    value: speech.show(main.value),
    compare: compare ? { label: compareLabel(snapshot, finding, compare.label, speech), value: speech.show(compare.value) } : null,
    counts: counts ? speech.t("home.counts", { failed: count(counts.part), count: count(counts.of) }) : null,
  };
}

/** Requests that failed, with their place. Null for every problem that counts something else. */
function muchOf({ evidence, targets }: Finding, { t }: Speech): string | null {
  const main = evidence[0];
  if (main?.label.key !== "evidence.error_ratio" || !main.counts || !targets[0]) return null;
  return `${t("home.failed_of", { node: { type: "node", value: targets[0] }, count: count(main.counts.of), failed: count(main.counts.part) })}.`;
}

function harmOf({ nodes }: HomeSnapshot, { targets, impact }: Finding, hasCounts: boolean, { t, say }: Speech): string {
  const kind = nodes.find((one) => one.id === targets[0])?.kind;
  return hasCounts && kind && TEXTS.has(kind) ? `${t(`home.harm.${kind}` as TextKey)}.` : say(impact);
}

export function problemContent(snapshot: HomeSnapshot, finding: Finding, speech: Speech): ProblemContent {
  const { t, say } = speech;
  const much = muchOf(finding, speech);
  return {
    finding,
    mark: finding.question ? "exposed" : finding.severity,
    tone: finding.severity,
    word: finding.nature === "preventive" && finding.severity !== "critical" ? t("ui.todo") : t(`severity.${finding.severity}`),
    since: finding.beganAt ? t("home.began", { time: time(finding.beganAt) }) : t("home.noticed", { time: time(finding.startedAt) }),
    doubts: [...(finding.doubt ? [say(finding.doubt)] : []), ...(finding.unconfirmedSince ? [t("card.unconfirmed")] : [])],
    title: say(finding.title),
    much,
    harm: harmOf(snapshot, finding, much !== null, speech),
    number: numberOf(snapshot, finding, speech),
  };
}

export type BandTone = Tone | "blind";

export interface AnswerContent {
  tone: BandTone;
  /** The problem that the sentence is about */
  lead: ProblemContent | null;
  /** The other open problems, the gravest first. Each has a field of its own. */
  others: ProblemContent[];
  /** Null where a tick or a question mark would say more than the sentence */
  mark: MarkKind | null;
  title: string;
  /** What the sentence rests on, and what else belongs to it */
  second: string[];
  /** What still works while something is wrong */
  works: string | null;
  hour: HourContent | null;
}

/** Said by the fields beside the answer */
const ON_FIELDS = new Set(["headline.more", "headline.todo"]);
/** Sentences for "read, but too little to judge". Every other unknown one means that something could not be read. */
const UNDECIDED = new Set(["headline.undecided", "headline.site_only"]);
/** The time while the app was off could not be checked completely: no tick. */
const UNSEEN = new Set(["headline.off_gap", "headline.off_gap_found"]);

function markOf({ headline: { tone, message, detail } }: HomeSnapshot): MarkKind | null {
  if (tone === "calm") return detail && UNSEEN.has(detail.key) ? null : "ok";
  if (tone === "change") return "info";
  if (tone === "critical" || tone === "warning") return tone;
  return UNDECIDED.has(message.key) ? "undecided" : "unknown";
}

export function worksOf({ glance }: HomeSnapshot, { t, nameOf }: Speech): string | null {
  const names = new Intl.ListFormat("en", { type: "unit" }).format(glance.fine.map(nameOf));
  const parts = [...glance.opens.map((one) => t("home.opens", { node: { type: "node", value: one } })), ...(names ? [t("home.works", { nodes: { type: "text", value: names } })] : [])];
  return parts.length > 0 ? parts.join(" · ") : null;
}

function restsOn({ glance: { watched, fine } }: HomeSnapshot, { t }: Speech): string[] {
  if (watched === 0) return [];
  return [fine.length === watched ? t("home.all_fine", { count: count(watched) }) : t("home.some_fine", { count: count(watched), fine: count(fine.length) })];
}

export function answerOf(snapshot: HomeSnapshot, speech: Speech): AnswerContent {
  const { headline, glance } = snapshot;
  const sorted = sortFindings(snapshot);
  const others = sorted.open.filter((one) => one !== sorted.lead).map((one) => problemContent(snapshot, one, speech));
  const detail = headline.detail && !(ON_FIELDS.has(headline.detail.key) && others.length > 0) ? [speech.say(headline.detail)] : [];
  return {
    tone: sorted.lead ? headline.tone : isBlind(snapshot) ? "blind" : headline.tone,
    lead: sorted.lead && problemContent(snapshot, sorted.lead, speech),
    others,
    mark: markOf(snapshot),
    title: speech.say(headline.message),
    second: [...(headline.tone === "calm" ? restsOn(snapshot, speech) : []), ...detail],
    works: sorted.lead ? worksOf(snapshot, speech) : null,
    hour: sorted.lead || !glance.hour ? null : hourContent(glance.hour, speech),
  };
}

export interface HourContent {
  place: string;
  /** Everything in one line */
  line: string;
  values: (number | null)[];
  usual: number | null;
  usualWord: string | null;
  from: string;
  to: string;
}

const HOUR = 3600;
const sum = (values: readonly (number | null)[]): number => values.reduce<number>((all, one) => all + (one ?? 0), 0);

export function hourContent({ place, start, stepSec, requests, failures, usualPerMinute }: PlaceHour, { t, show }: Speech): HourContent {
  const node = { type: "node", value: place } as const;
  const read = requests.filter((one) => one !== null).length * stepSec;
  const all = count(sum(requests));
  const line = (): string => {
    const duration = { type: "duration", value: read } as const;
    if (failures === null) return read < HOUR ? t("home.hour_requests_part", { node, count: all, duration }) : `${t("home.hour_requests", { node })}: ${show(all)}`;
    const values = { node, count: all, failed: count(failures) };
    if (read < HOUR) return t("home.hour_part", { ...values, duration });
    return sum(requests) === 0 ? t("home.hour_none", { node }) : t("home.hour", values);
  };
  const usual = usualPerMinute === null ? null : (usualPerMinute * stepSec) / 60;
  return {
    place, line: line(), values: requests, usual,
    usualWord: usualPerMinute === null ? null : t("home.usual_per_minute", { count: count(Math.round(usualPerMinute)) }),
    from: show(time(start)), to: show(time(new Date(Date.parse(start) + requests.length * stepSec * 1000).toISOString())),
  };
}

const placesIn = ({ params = {} }: Message): string[] => Object.values(params).flatMap((one) => (one.type === "node" ? [one.value] : []));
const keyed = (one: Message): string => [one.key, ...placesIn(one)].join(" ");

/** What the answer says, without its numbers. It is announced when this changes: another sentence, or a further problem. */
export const meaningOf = ({ headline, findings }: HomeSnapshot): string =>
  JSON.stringify([headline.tone, keyed(headline.message), headline.detail && keyed(headline.detail), findings.filter((one) => one.status === "open" && one.foldedAt === null).map((one) => `${one.id} ${one.startedAt}`).toSorted()]);

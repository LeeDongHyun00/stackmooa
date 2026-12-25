// The values of an opened place: what is shown, in which order and in which words. Knows nothing about looks.

import type { CardFact, CardList, CoverageRow, TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { ago, readAt, type Stamp } from "./stamp.ts";
import { type Clock, trendContent, type TrendContent } from "./trendContent.ts";

export interface WatchedContent { key: string; name: string; isUnread: boolean; word: string; notes: string[] }
export interface GroupContent { key: string; level: string | null; title: string; subjects: string[] }
export interface FactContent { key: string; name: string; value: string; readAt: Stamp | null }

export type Section =
  | { type: "watching"; title: string; unread: string | null; rows: WatchedContent[] }
  | { type: "trends"; gapNote: string | null; rows: TrendContent[] }
  | { type: "list"; key: string; title: string; readAt: Stamp | null; /** Said when it could not be read, or when nothing was found */ note: string | null; groups: GroupContent[]; levelNote: string | null }
  | { type: "facts"; rows: FactContent[] }
  | { type: "nothing" }
  | { type: "console"; url: string };

const isUnread = ({ capability, reading }: CoverageRow): boolean => capability === "on" && reading !== "ok";
const counted = (value: number) => ({ count: { type: "count" as const, value } });

/** [state, reason]. Of an item that cannot be read, the verdict from before is not repeated. */
function wordsOf(row: CoverageRow): [word: TextKey, reason: TextKey | null] {
  const reason = row.reason && (`reason.${row.reason}` as const);
  if (row.capability !== "on") return [`capability.${row.capability}`, reason];
  if (isUnread(row)) return ["reading.unavailable", reason];
  return [`verdict.${row.verdict}`, row.verdictReason && `reason.${row.verdictReason}`];
}

function lastRead({ t }: Speech, { lastSuccessAt }: CoverageRow, asOf: string): string {
  if (lastSuccessAt === null) return t("node_card.never_read");
  const duration = ago(Date.parse(lastSuccessAt), asOf);
  return duration ? t("node_card.last_read", { duration }) : t("node_card.read_now");
}

function watchedContent(speech: Speech, row: CoverageRow, asOf: string): WatchedContent {
  const { t, say } = speech;
  const [word, reason] = wordsOf(row);
  const why = [...(reason ? [t(reason)] : []), ...(row.capability === "on" ? [lastRead(speech, row, asOf)] : [])];
  return {
    key: `${row.itemId} ${row.target}`,
    name: say({ key: `item.${row.itemId}` }),
    isUnread: isUnread(row),
    word: t(word),
    notes: [
      ...(why.length > 0 ? [why.join(" · ")] : []),
      ...(row.missingPermissions.length > 0 ? [t("node_card.missing_permissions", { names: { type: "text", value: row.missingPermissions.join(", ") } })] : []),
    ],
  };
}

function watchingSection(speech: Speech, coverage: CoverageRow[], asOf: string): Section {
  const { t } = speech;
  const unread = coverage.filter(isUnread).length;
  return {
    type: "watching",
    title: t("node_card.watching", counted(coverage.length)),
    unread: unread > 0 ? t("node_card.watching_unread", counted(unread)) : null,
    rows: coverage.toSorted((a, b) => Number(isUnread(b)) - Number(isUnread(a))).map((row) => watchedContent(speech, row, asOf)),
  };
}

/** Not read (null) and read but empty are two different things. */
function listSection(speech: Speech, { set, label, groups, at }: CardList, asOf: string): Section {
  const { t, say } = speech;
  const isGraded = set.startsWith("advisor.");
  return {
    type: "list",
    key: set,
    title: say(label),
    readAt: at === null ? null : readAt(speech, Date.parse(at), asOf),
    note: groups === null ? `${t("health.unknown")}. ${t("node_card.not_read_list")}` : groups.length === 0 ? t("node_card.empty_list") : null,
    groups: (groups ?? []).map(({ groupKey, level, title, subjects }) => ({ key: groupKey, level: isGraded ? t(`node_card.level.${level}`) : null, title: say(title), subjects })),
    levelNote: isGraded && groups !== null && groups.length > 0 ? t("node_card.level_note") : null,
  };
}

const factContent = (speech: Speech, { fact, label, value, at }: CardFact, asOf: string): FactContent =>
  ({ key: fact, name: speech.say(label), value: value === null ? speech.t("health.unknown") : speech.show(value), readAt: at === null ? null : readAt(speech, Date.parse(at), asOf) });

/** All details in their order. What cannot be read now comes first. */
export function detailSections({ trends, facts, lists, coverage, consoleUrl }: TargetDetail, clock: Clock, speech: Speech): Section[] {
  const { t } = speech;
  const { asOf } = clock;
  const watching = coverage.length > 0 ? [watchingSection(speech, coverage, asOf)] : [];
  const isBlind = coverage.some(isUnread);
  return [
    ...(isBlind ? watching : []),
    ...(trends.length > 0 ? [{ type: "trends" as const, gapNote: trends.some((one) => one.values.includes(null)) ? t("node_card.gap") : null, rows: trends.map((one) => trendContent(speech, one, clock)) }] : []),
    ...lists.map((one) => listSection(speech, one, asOf)),
    ...(facts.length > 0 ? [{ type: "facts" as const, rows: facts.map((one) => factContent(speech, one, asOf)) }] : []),
    ...(trends.length + facts.length + lists.length === 0 ? [{ type: "nothing" as const }] : []),
    ...(isBlind ? [] : watching),
    ...(consoleUrl === null ? [] : [{ type: "console" as const, url: consoleUrl }]),
  ];
}

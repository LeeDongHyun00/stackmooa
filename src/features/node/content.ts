// 돌의 카드에 무엇을, 어떤 순서와 말로 보일지. 생김새를 모르므로 다른 모양의 화면이 그대로 가져다 쓸 수 있다.

import type { CardFact, CardList, CoverageRow, Finding, HomeSnapshot, TargetDetail, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { type PlaceState, placeState } from "../state/placeState.ts";
import { ago, readAt, type Stamp } from "./stamp.ts";
import { type Clock, trendContent, type TrendContent } from "./trendContent.ts";

export interface ProblemContent {
  key: string;
  tone: Finding["severity"] | "away";
  title: string;
  /** 위험도나, 접어 두었다는 말 */
  kind: string;
  impact: string;
  /** 언제부터인지. 미리 챙길 일은 앱이 처음 본 때밖에 모르므로 null이다. */
  since: Stamp | null;
  /** 다시 확인하지 못하고 있다는 말 */
  unconfirmed: string | null;
}

/** 첫눈에 보일 것. 사용자는 판단하지 않아 mark와 word가 없다. */
export interface NowContent {
  kind: string | undefined;
  mark: PlaceState["mark"] | "ok";
  word: string | null;
  summary: string | null;
  reason: string | null;
  /** 이 상태를 만든 일. 제목은 summary와 같다. */
  cause: ProblemContent | null;
  /** 무엇을 하는 곳인지 */
  hint: string | null;
}

export interface CardContent {
  name: string;
  now: NowContent;
  /** 이곳에 걸린 다른 일. 접어 둔 일은 뒤에 온다. */
  problems: ProblemContent[];
}

export interface WatchedContent { key: string; name: string; isUnread: boolean; word: string; notes: string[] }
export interface GroupContent { key: string; level: string | null; title: string; subjects: string[] }
export interface FactContent { key: string; name: string; value: string; readAt: Stamp | null }

export type Section =
  | { type: "watching"; title: string; unread: string | null; rows: WatchedContent[] }
  | { type: "trends"; gapNote: string | null; rows: TrendContent[] }
  | { type: "list"; key: string; title: string; readAt: Stamp | null; /** 읽지 못했거나 0건이라는 말 */ note: string | null; groups: GroupContent[]; levelNote: string | null }
  | { type: "facts"; rows: FactContent[] }
  | { type: "nothing" }
  | { type: "console"; url: string };

const isAway = ({ status, foldedAt }: Finding): boolean => status === "accepted" || foldedAt !== null;
const isUnread = ({ capability, reading }: CoverageRow): boolean => capability === "on" && reading !== "ok";
const counted = (value: number) => ({ count: { type: "count" as const, value } });

/** 이곳에 걸린 일과, 이곳의 일이지만 접어 둔 것(A-15). 끝난 일은 "오늘 있었던 일"에 있다. */
function problemsOf(findings: Finding[], { target, findingIds }: TargetState): Finding[] {
  return findings
    .filter((one) => one.status !== "resolved" && (findingIds.includes(one.id) || (isAway(one) && one.targets.includes(target))))
    .toSorted((a, b) => Number(isAway(a)) - Number(isAway(b)));
}

function problemContent({ t, say }: Speech, one: Finding, asOf: string): ProblemContent {
  const duration = ago(Date.parse(one.startedAt), asOf);
  return {
    key: `${one.id} ${one.startedAt}`,
    tone: isAway(one) ? "away" : one.severity,
    title: say(one.title),
    kind: isAway(one) ? t("node_card.put_away") : t(`severity.${one.severity}`),
    impact: say(one.impact),
    since: one.nature === "preventive" ? null : { at: one.startedAt, text: duration ? t("card.since_long", { duration }) : t("node_card.since_now") },
    unconfirmed: one.unconfirmedSince === null ? null : t("card.unconfirmed"),
  };
}

/**
 * 카드의 첫눈과 걸린 일. 돌, 목록과 같은 화면(snapshot)에서 읽는다.
 * 자세한 값의 답이 늦어도 서로 다른 말을 하지 않는다.
 */
export function cardContent({ states, nodes, findings, asOf }: HomeSnapshot, target: string, speech: Speech): CardContent {
  const { t, say, nameOf } = speech;
  const state = states.find((one) => one.target === target);
  const kind = nodes.find((one) => one.id === target)?.kind;
  const { mark, word } = placeState(kind, state);
  // 사용자는 판단하지 않는다. 걸린 일은 그 일이 난 곳의 카드에 있다.
  const here = state && word !== null ? problemsOf(findings, state) : [];
  const cause = here.find((one) => !isAway(one) && JSON.stringify(one.title) === JSON.stringify(state?.summary));
  const reason = state?.reason && (`reason.${state.reason}` as const);
  const hintKey = `node_hint.${kind}`;
  const hint = say({ key: hintKey });
  return {
    name: nameOf(target),
    now: {
      kind,
      mark: mark ?? (word === "health.ok" ? "ok" : null),
      word: word && t(word),
      summary: state ? say(state.summary) : null,
      // 판단할 규칙이 없는 곳은 까닭이 곧 상태의 말이다.
      reason: word !== null && reason && reason !== word ? t(reason) : null,
      cause: cause ? problemContent(speech, cause, asOf) : null,
      hint: hint === hintKey ? null : hint,
    },
    problems: here.filter((one) => one !== cause).map((one) => problemContent(speech, one, asOf)),
  };
}

/** [상태, 까닭]. 읽지 못한 항목의 앞선 판단은 말하지 않는다. */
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

/** 못 읽은 것(null)과 읽었는데 0건인 것을 다르게 말한다. */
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

/** 자세한 값(10-7, 10-8)을 보일 순서대로. 지금 읽지 못하는 항목이 있으면 그것이 맨 앞이다. */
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

// 노드 카드(H-3)의 추세, 글자 상태와 목록(10-8, 3-5). 무엇을 보일지는 registry/items.json의 card가 정한다.

import type { Message, MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { NodeKind } from "../../../docs/stage1/contracts/ingest.ts";
import type { DemoDetail } from "../../../docs/stage1/contracts/demo.ts";
import type { InventoryObject } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry, Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { CardFact, CardList, Evidence, Finding, Trend } from "../../../docs/stage1/contracts/screen.ts";
import { visibleFindings, type EngineState } from "./engine.ts";
import type { Texts } from "./format.ts";
import { coverageRows, type MonitorInput } from "./monitor.ts";
import { seen, type Seen } from "./seen.ts";
import { trendOf } from "./trend.ts";
import { whyUnknownPlace } from "./verdict.ts";
import { byText, expireCoverage, nearest, readFact, readObjects, seconds, targetsOf, type World } from "./world.ts";

export interface CardInput { world: World; vocabulary: Vocabulary; registry: ItemRegistry; texts: Texts; now: number }

const HOUR_SEC = 3600;
const LEVELS = { ERROR: 3, WARN: 2, INFO: 1 } as const;

function kindOf(world: World, target: string): string {
  return world.topology.nodes.find((node) => node.id === target)?.kind
    ?? `group.${world.topology.groups.find((group) => group.id === target)?.provider}`;
}

function namesFor({ world, registry }: CardInput, target: string): string[] {
  const kind = kindOf(world, target);
  return registry.items.filter((item) => (item.showOn as string[]).includes(kind)).flatMap((item) => item.card);
}

/** 이 값을 가진 곳. 돌 자신이 가질 수 있는 값이면 자신이고, 아니면 가장 가까운 곳이다. */
function sourceOf(input: CardInput, on: Vocabulary["metrics"][number]["on"], target: string): string | undefined {
  const places = on.flatMap((kind) => targetsOf(input.world, kind));
  return places.includes(target) ? target : nearest(input.world, target, places)[0];
}

/** 이 값을 주는 항목을 지금 읽고 있는가. 끊겼거나 권한을 잃어 읽지 못하면 앞서 읽은 값을 지금의 값처럼 보이지 않는다. 언제까지 읽었는지(at)는 남긴다. */
function isReadNow({ world, registry, now }: CardInput, name: string, source: string): boolean {
  const ids = registry.items.filter((item) => item.card.includes(name)).map((item) => item.id);
  const rows = expireCoverage(world, now).coverage.filter((row) => ids.includes(row.itemId) && row.capability !== "not_applicable");
  const near = nearest(world, source, rows.map((row) => row.target));
  const mine = rows.filter((row) => row.target === source || (!rows.some((one) => one.target === source) && near.includes(row.target)));
  return !mine.length || mine.some((row) => row.capability === "on" && row.reading === "ok");
}

/** 공급자의 값을 아는 낱말이면 번역하고, 모르는 값은 그대로 보여 준다. */
function termOf(value: string | boolean, texts: Texts): MessageParam {
  return Object.hasOwn(texts, `term.${value}`) ? { type: "term", value: String(value) } : { type: "text", value: String(value) };
}

export function cardFacts(input: CardInput, target: string): CardFact[] {
  return namesFor(input, target).flatMap((name): CardFact[] => {
    const entry = input.vocabulary.facts.find((one) => one.name === name);
    if (!entry) return [];
    const source = sourceOf(input, entry.on, target);
    const value = source ? readFact(input.world, name, source, input.now) : undefined;
    // 없다는 것을 아는 값(백업이 없는 플랜의 마지막 백업)은 "모름"으로 보이지 않게 줄을 두지 않는다.
    if (value === null) return [];
    const at = input.world.facts.filter((one) => one.fact === name && one.target === source && !one.domain && seconds(one.at) <= input.now).at(-1)?.at ?? null;
    const isKnown = source !== undefined && isReadNow(input, name, source) && (typeof value === "string" || typeof value === "boolean");
    return [{ fact: name, label: { key: `fact.${name}` }, value: isKnown ? termOf(value, input.texts) : null, at }];
  });
}

function titleOf(set: string, groupKey: string, objects: InventoryObject[], texts: Texts): Message {
  const wanted = `advisor.${groupKey}.title`;
  const key = Object.hasOwn(texts, wanted) ? wanted : set.startsWith("advisor.") ? "advisor.unknown.title" : `set.${set}.group`;
  return { key, params: { count: { type: "count", value: objects.length } } };
}

export function cardLists(input: CardInput, target: string): CardList[] {
  return namesFor(input, target).flatMap((name): CardList[] => {
    const entry = input.vocabulary.objectSets.find((one) => one.name === name);
    if (!entry) return [];
    const source = sourceOf(input, entry.on, target);
    const found = source ? readObjects(input.world, name, source, input.now) : undefined;
    const label = { key: `set.${name}` };
    if (!found) return [{ set: name, label, groups: null, at: null }];
    // An empty list that was only read in part doesn't say that there is nothing.
    if (!isReadNow(input, name, source!) || (!found.complete && !found.objects.length)) return [{ set: name, label, groups: null, at: found.asOf }];
    const groups = [...new Set(found.objects.map((one) => one.groupKey))].map((groupKey) => {
      const mine = found.objects.filter((one) => one.groupKey === groupKey).toSorted((a, b) => byText(a.key, b.key));
      const level = mine.map((one) => one.level).toSorted((a, b) => LEVELS[b] - LEVELS[a])[0]!;
      return { groupKey, title: titleOf(name, groupKey, mine, input.texts), level, subjects: mine.map((one) => one.label) };
    });
    return [{ set: name, label, groups: groups.toSorted((a, b) => LEVELS[b.level] - LEVELS[a.level] || byText(a.groupKey, b.groupKey)), at: found.asOf }];
  });
}

/** The first problem that is going on at this place. Its numbers are the ones the answer and the road say. */
function problemAt(input: CardInput & MonitorInput, state: EngineState, target: string): Finding | undefined {
  return visibleFindings(input, state).find((one) => one.status === "open" && one.unconfirmedSince === null && one.nature === "incident" && one.id.split("|")[1] === target);
}

export function cardTrends(input: CardInput, target: string, problem?: Finding): Trend[] {
  return [...new Set(namesFor(input, target))].flatMap((name) => {
    const entry = input.vocabulary.metrics.find((one) => one.name === name);
    const source = entry && sourceOf(input, entry.on, target);
    return (source && trendOf(input, name, source, isReadNow(input, name, source), toldBy(problem, name, source))) || [];
  });
}

const toldBy = (problem: Finding | undefined, metric: string, target: string): Evidence | null =>
  problem?.evidence.find((one) => one.metric === metric && one.target === target && one.windowSec !== null) ?? null;

const DIRECT: NodeKind[] = ["vercel.functions", "supabase.edge_functions", "supabase.database"];

/** Why the app can't tell whether the place exists. */
function whyUnknown(input: CardInput & MonitorInput, target: string, kind: NodeKind): Message {
  const reason = whyUnknownPlace(input, target, kind);
  if (kind === "vercel.functions" && reason !== "not_checked_yet") return { key: "note.functions_unknown" };
  return { key: kind === "supabase.edge_functions" && reason === "missing_permission" ? "note.edge_functions_unknown" : `reason.${reason}` };
}

/** A connection that was turned away was not opened. */
const openedIn = ({ requests, serverErrors, clientErrors }: Seen): number => Math.max(0, requests - serverErrors - clientErrors);

/** What the map leaves out: connections nobody can see, why a place is unknown, and how often realtime was opened. */
export function cardNotes(input: CardInput & MonitorInput, target: string): Message[] {
  const node = input.world.topology.nodes.find((one) => one.id === target);
  if (!node) return [];
  if (node.presence === "unknown") return [whyUnknown(input, target, node.kind)];
  const openings = node.kind === "supabase.realtime" && isReadNow(input, "http.requests", target) ? openedIn(seen(input, target, HOUR_SEC)) : 0;
  return [
    ...(openings ? [{ key: "note.realtime_openings", params: { count: { type: "count" as const, value: openings } } }] : []),
    ...(DIRECT.includes(node.kind) ? [{ key: "note.direct_database" }] : []),
  ];
}

/** 돌을 눌렀을 때의 카드. 대시보드 주소는 사용자의 프로젝트를 연결해야 알 수 있어 데모에서는 없다. */
export function cardOf(input: CardInput & MonitorInput, state: EngineState, target: string): DemoDetail {
  const { groups, nodes } = input.world.topology;
  const { label } = [...groups, ...nodes].find((one) => one.id === target)!;
  const notes = cardNotes(input, target);
  return {
    target, label, trends: cardTrends(input, target, problemAt(input, state, target)), facts: cardFacts(input, target), lists: cardLists(input, target),
    coverage: coverageRows(input, state, target, kindOf(input.world, target)), consoleUrl: null, ...(notes.length ? { notes } : {}),
  };
}

// 화면(HomeSnapshot)을 그릴 것으로 바꾼다. 자리는 layout과 labels가, 뜻은 여기서 정한다.

import type { FlowEdge, FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import type { EdgeFlow, Health, HomeSnapshot, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { placeLabels, widthOf } from "./labels.ts";
import { type Box, curveBetween, drawn, type Layout, pathOf, placeStones, type Point, sample } from "./layout.ts";

export interface Route { id: string; d: string; points: Point[]; length: number; /** 바닥을 돌 밑으로 둥글게 밀어 넣을 끝. 속이 비치는 돌의 끝은 뺀다. */ caps: Point[]; flow: EdgeFlow; isAssumed: boolean; isProbed: boolean }
export interface Volume { edge: string; text: string; at: Point; isFailing: boolean }
export interface Stone { id: string; kind: string; box: Box; look: StoneLook; label: string }
export interface Zone { id: string; box: Box; name: Point }
export interface FlowPicture { layout: Layout; zones: Zone[]; stones: Stone[]; routes: Route[]; volumes: Volume[] }

/** --font-small의 크기. 창 폭 1500px부터 14px이고, 그때 흐름도는 넉넉히 940px쯤이다. */
export const smallFont = (width: number): number => (width < 900 ? 13 : 14);

/** 요청 수처럼 지금의 값만 적은 문장. 여기에 없으면 정보여도 표시를 단다. 실패를 적은 글 옆에 정상처럼 보이는 돌을 두지 않기 위해서다. */
const PLAIN_SUMMARIES = ["client", "database", "few", "group", "probe_only", "requests", "site"].map((name) => `summary.${name}`);

export interface StoneLook {
  /** 돌에 다는 표시. 달지 않으면 null */
  mark: Exclude<Health, "ok"> | null;
  /** 미리 챙길 일이 있다는 작은 점 */
  hasTodo: boolean;
}

export function lookOf({ health, confidence, summary, findingIds }: TargetState): StoneLook {
  const isQuiet = health === "ok" || (health === "info" && confidence === "confirmed" && PLAIN_SUMMARIES.includes(summary.key));
  return { mark: isQuiet ? null : health, hasTodo: isQuiet && findingIds.length > 0 };
}

/** 스크린리더가 읽는 이름, 상태, 한 문장. 판단하지 않은 곳은 정상이라고 말하지 않는다. */
export function labelOf(state: TargetState, { nameOf, say, t }: Speech): string {
  const { mark, hasTodo } = lookOf(state);
  const isFine = state.health === "ok" && state.verdict === "clear";
  const status = mark ? t(`health.${mark}`) : hasTodo ? t("ui.todo") : isFine ? t("health.ok") : null;
  return `${[nameOf(state.target), status].filter(Boolean).join(", ")}. ${say(state.summary)}`;
}

export function volumeText({ perMinute, basis }: EdgeFlow, { t }: Speech): string {
  if (perMinute === null) return t("ui.unknown_volume");
  const text = t("ui.per_minute", { count: { type: "count", value: perMinute } });
  return basis === "estimated" ? t("flow.estimated", { volume: { type: "text", value: text } }) : text;
}

const UNKNOWN_FLOW = { perMinute: null, errorRatio: null, latencyMs: null, windowSec: 0, failing: false, slow: false, basis: "unknown" } as const;

export interface Way { edge: FlowEdge; from: FlowNode; to: FlowNode; flow: EdgeFlow }

/** 그린 돌 사이의 길과 그 흐름. 흐름을 받지 못한 길은 모르는 길이다. */
export function waysOf({ nodes, edges, flows }: Pick<HomeSnapshot, "nodes" | "edges" | "flows">): Way[] {
  const byId = new Map(drawn(nodes).map((node) => [node.id, node]));
  const flowOf = new Map(flows.map((flow) => [flow.edge, flow]));
  return edges.flatMap((edge) => {
    const [from, to] = [byId.get(edge.from), byId.get(edge.to)];
    return from && to ? [{ edge, from, to, flow: flowOf.get(edge.id) ?? { edge: edge.id, ...UNKNOWN_FLOW } }] : [];
  });
}

export function mapOf(snapshot: HomeSnapshot, width: number, height: number, speech: Speech): FlowPicture {
  const { nodes, states, groups, findings } = snapshot;
  const layout = placeStones(width, height, nodes);
  // 접어 둔 일은 돌에 알리지 않는다. 노드 카드가 찾을 수 있게 findingIds에는 남아서 온다.
  const folded = new Set(findings.filter(({ foldedAt }) => foldedAt !== null).map(({ id }) => id));
  const stateOf = new Map(states.map((state) => [state.target, { ...state, findingIds: state.findingIds.filter((id) => !folded.has(id)) }]));
  // 자리를 모르는 공급자의 묶음은 그리지 않는다.
  const zones = groups.filter(({ provider }) => provider in layout.zones).map(({ id, provider }) => ({ id, provider, ...layout.zones[provider] }));
  const ways = waysOf(snapshot);
  const lookFor = (id: string): StoneLook => {
    const state = stateOf.get(id);
    return state ? lookOf(state) : { mark: "unknown", hasTodo: false };
  };
  const isSolid = (id: string): boolean => lookFor(id).mark !== "unknown";
  const routes = ways.flatMap(({ edge, from, to, flow }): Route[] => {
    const curve = curveBetween(layout, from.id, to.id);
    return curve ? [{ id: edge.id, d: pathOf(curve), ...sample(curve), caps: [...(isSolid(from.id) ? [curve[0]] : []), ...(isSolid(to.id) ? [curve[3]] : [])], flow, isAssumed: edge.evidence === "assumed", isProbed: from.kind === "client" && to.kind === "vercel.site" }] : [];
  });
  // 데이터베이스로 모이는 길은 좁아서 글자를 두지 않는다. 표에는 있다.
  const crowded = new Set(ways.filter(({ to }) => to.kind === "supabase.database").map(({ edge }) => edge.id));
  const spoken = routes.filter((route) => !crowded.has(route.id)).map((route) => ({ ...route, text: volumeText(route.flow, speech) }));
  const spots = placeLabels(spoken.map(({ id, points, text }) => ({ id, points, width: widthOf(text, smallFont(layout.width)) })), routes.map((route) => route.points), layout, zones.map((zone) => zone.provider));
  return {
    layout, zones, routes,
    stones: drawn(nodes).map(({ id, kind }) => {
      const state = stateOf.get(id);
      const label = state ? labelOf(state, speech) : `${speech.nameOf(id)}, ${speech.t("health.unknown")}`;
      return { id, kind, box: layout.stones.get(id)!, look: lookFor(id), label };
    }),
    volumes: spoken.map(({ id, text, flow }) => ({ edge: id, text, at: spots.get(id)!, isFailing: flow.failing })),
  };
}

// 화면(HomeSnapshot)을 그릴 것으로 바꾼다. 자리는 layout과 labels가, 뜻은 여기서 정한다.

import type { FlowEdge, FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import type { EdgeFlow, HomeSnapshot, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { type PlaceState, placeState } from "../state/placeState.ts";
import { markOn, placeLabels, widthOf } from "./labels.ts";
import { type Box, curveBetween, drawn, type Layout, pathOf, placeStones, type Point, sample } from "./layout.ts";

export interface Route { id: string; from: string; to: string; d: string; points: Point[]; length: number; /** 바닥을 돌 밑으로 둥글게 밀어 넣을 끝. 속이 비치는 돌의 끝은 뺀다. */ caps: Point[]; flow: EdgeFlow; isAssumed: boolean; isProbed: boolean }
export interface Volume { edge: string; text: string; at: Point; isFailing: boolean }
export interface Stone { id: string; kind: string; box: Box; look: StoneLook; label: string }
export interface Zone { id: string; box: Box; name: Point }
export interface FlowPicture { layout: Layout; zones: Zone[]; stones: Stone[]; routes: Route[]; volumes: Volume[] }

/** --font-small의 크기. 창 폭 1500px부터 14px이고, 그때 흐름도는 넉넉히 940px쯤이다. */
export const smallFont = (width: number): number => (width < 900 ? 13 : 14);

export interface StoneLook {
  /** 돌에 다는 표시. 달지 않으면 null */
  mark: PlaceState["mark"];
  /** 미리 챙길 일이 있다는 작은 점 */
  hasTodo: boolean;
}

/** 돌의 모습과 스크린리더가 읽는 이름, 상태, 한 문장. 상태는 앱에 하나뿐인 placeState가 정한다. */
function stoneOf(id: string, kind: string, state: TargetState | undefined, folded: ReadonlySet<string>, { nameOf, say, t }: Speech): Pick<Stone, "look" | "label"> {
  const { mark, word } = placeState(kind, state);
  const named = [nameOf(id), ...(word ? [t(word)] : [])];
  if (!state) return { look: { mark, hasTodo: false }, label: named.join(", ") };
  // 위험, 주의, 정보의 표시는 그 문제를 이미 말한다. 접어 둔 일은 알리지 않는다. 노드 카드가 찾을 수 있게 findingIds에는 남아서 온다.
  const isTold = mark === "critical" || mark === "warning" || mark === "info";
  const hasTodo = word !== null && !isTold && state.findingIds.some((finding) => !folded.has(finding));
  return { look: { mark, hasTodo }, label: `${[...named, ...(hasTodo ? [t("ui.todo")] : [])].join(", ")}. ${say(state.summary)}` };
}

export function volumeText({ perMinute, basis }: EdgeFlow, { t }: Speech): string {
  if (perMinute === null) return t("ui.unknown_volume");
  const text = t("ui.per_minute", { count: { type: "count", value: perMinute } });
  return basis === "estimated" ? t("flow.estimated", { volume: { type: "text", value: text } }) : text;
}

const UNKNOWN_FLOW = { perMinute: null, errorRatio: null, latencyMs: null, windowSec: 0, failing: false, slow: false, basis: "unknown" } as const;

export interface Way { edge: FlowEdge; from: FlowNode; to: FlowNode; flow: EdgeFlow }

/** 돌과 바로 이어진 길과 돌. 돌에 올리거나 초점을 두면 이것만 도드라진다. */
export function nearOf(routes: readonly Pick<Route, "id" | "from" | "to">[], id: string | null): ReadonlySet<string> {
  if (id === null) return new Set();
  return new Set([id, ...routes.filter(({ from, to }) => from === id || to === id).flatMap((route) => [route.id, route.from, route.to])]);
}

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
  const folded = new Set(findings.filter(({ foldedAt }) => foldedAt !== null).map(({ id }) => id));
  const stones = drawn(nodes).map(({ id, kind }): Stone => ({ id, kind, box: layout.stones.get(id)!, ...stoneOf(id, kind, states.find(({ target }) => target === id), folded, speech) }));
  // 자리를 모르는 공급자의 묶음은 그리지 않는다.
  const zones = groups.filter(({ provider }) => provider in layout.zones).map(({ id, provider }) => ({ id, provider, ...layout.zones[provider] }));
  const ways = waysOf(snapshot);
  const hollow = new Set(stones.filter(({ look }) => look.mark === "unknown").map(({ id }) => id));
  const routes = ways.flatMap(({ edge, from, to, flow }): Route[] => {
    const curve = curveBetween(layout, from.id, to.id);
    return curve ? [{ id: edge.id, from: from.id, to: to.id, d: pathOf(curve), ...sample(curve), caps: [...(hollow.has(from.id) ? [] : [curve[0]]), ...(hollow.has(to.id) ? [] : [curve[3]])], flow, isAssumed: edge.evidence === "assumed", isProbed: from.kind === "client" && to.kind === "vercel.site" }] : [];
  });
  // 데이터베이스로 모이는 길은 좁아서 글자를 두지 않는다. 표에는 있다.
  const crowded = new Set(ways.filter(({ to }) => to.kind === "supabase.database").map(({ edge }) => edge.id));
  const spoken = routes.filter((route) => !crowded.has(route.id)).map((route) => ({ ...route, text: volumeText(route.flow, speech) }));
  const spots = placeLabels(spoken.map(({ id, points, text }) => ({ id, points, width: widthOf(text, smallFont(layout.width)) })), routes.map((route) => route.points), layout, zones.map((zone) => zone.provider), stones.filter(({ look }) => look.mark !== null).map(({ box }) => markOn(box)));
  return {
    layout, zones, stones, routes,
    volumes: spoken.map(({ id, text, flow }) => ({ edge: id, text, at: spots.get(id)!, isFailing: flow.failing })),
  };
}

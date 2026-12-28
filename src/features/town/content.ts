// What the new map says, from the picture that Rust sent. Words of places and roads come from today's map, so the table can't disagree with it.

import type { HomeSnapshot, EdgeFlow } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { type PlaceContent, placesOf } from "../flow/places.ts";
import { isBlind, type RoadContent, roadsOf } from "../flow/roads.ts";
import type { SignKind } from "../flow/signs.ts";
import type { TownContent } from "./plan.ts";

/** Colour of a plate: something fails or stands open, a caution, not read, or nothing to say */
export type Plate = "critical" | "warning" | "unknown" | "plain";
/** Paint of the piece that belongs to one road alone */
type Paint = "failing" | "slow" | null;

export interface TownRoadContent extends RoadContent {
  arrows: SignKind | null;
  paint: Paint;
  /** What is unusual on it. Everything else is told when it is pointed at. */
  tag: string | null;
  /** Requests were counted on it, so its arrows run when a new minute was read. Where nobody came, nothing runs. */
  isCounted: boolean;
}
export interface TownPlaceContent extends PlaceContent { plate: Plate }
export interface TownWords {
  plan: TownContent;
  places: Map<string, TownPlaceContent>;
  roads: Map<string, TownRoadContent>;
  /** Somewhere stands a "?" and has to be explained. */
  isAsking: boolean;
}

/** Which road a sign speaks of where several leave on one piece: trouble first, then what is unusual, then what nobody knows */
export function weightOf({ paint, tag, arrows }: TownRoadContent): number {
  if (paint) return paint === "failing" ? 5 : 4;
  if (tag) return 3;
  return arrows === "unknown" ? 2 : arrows ? 1 : 0;
}

/** More or fewer requests than usual: then the number of them is the news. */
const UNUSUAL = new Set(["sb-4.traffic-up", "sb-4.traffic-down"]);
/** Nobody can count what these send to the database, on no service. An empty road says so better than a "?" for ever. */
const NEVER_COUNTED = new Set(["supabase.storage", "supabase.realtime", "supabase.edge_functions"]);

const PLATE: Record<PlaceContent["clay"], Plate> = { ok: "plain", undecided: "plain", warning: "warning", critical: "critical", exposed: "critical", unknown: "unknown" };

/** The failure was counted on this road, and not only passed on from behind it. */
const isOwnFailure = (flow: EdgeFlow | undefined): boolean => flow !== undefined && flow.failing && (flow.errorRatio !== null || flow.lasting === true);

function arrowsOf(snapshot: HomeSnapshot, road: RoadContent, flow: EdgeFlow | undefined, isUnread: (id: string) => boolean): SignKind | null {
  // Arrows tell the direction, so a road stays marked while nobody comes.
  if (road.sign === null) return flow?.perMinute === 0 && road.look !== "blind" ? "ok" : null;
  // It only passes on what fails behind it: the site itself opens.
  if (road.sign === "failing" && !isOwnFailure(flow)) return "ok";
  if (road.sign !== "unknown") return road.sign;
  // The first values are on their way: that nothing is known yet is said by the headline.
  if (snapshot.headline.tone === "starting") return null;
  const kindOf = (id: string): string => snapshot.nodes.find((one) => one.id === id)?.kind ?? "";
  if (NEVER_COUNTED.has(kindOf(road.from)) && kindOf(road.to) === "supabase.database") return null;
  if (road.look === "unsure") return "unknown";
  // Visits to a site without functions are never counted either.
  return kindOf(road.to) !== "vercel.site" || isUnread(road.from) || isUnread(road.to) ? "unknown" : null;
}

function roadOf(snapshot: HomeSnapshot, road: RoadContent, isUnread: (id: string) => boolean): TownRoadContent {
  const flow = snapshot.flows.find((one) => one.edge === road.id);
  const arrows = arrowsOf(snapshot, road, flow, isUnread);
  // Also on a road that is only our best guess: what fails on it was counted.
  const paint = arrows === "failing" || arrows === "slow" ? arrows : null;
  const isUnusual = snapshot.findings.some((one) => one.status === "open" && UNUSUAL.has(one.ruleId) && one.targets.includes(road.from) && one.targets.includes(road.to));
  const loud = paint && road.label.find((one) => one.isLoud)?.text;
  return {
    ...road, arrows, paint,
    tag: loud ?? (isUnusual && flow?.perMinute != null ? road.volume : null),
    isCounted: flow !== undefined && (flow.perMinute ?? 0) > 0 && flow.basis !== "unknown",
  };
}

export function townWords(snapshot: HomeSnapshot, speech: Speech): TownWords {
  const blind = isBlind(snapshot);
  const places = placesOf(snapshot, blind, speech).map((one): TownPlaceContent => ({ ...one, plate: PLATE[one.clay] }));
  const unread = new Set(places.filter(({ plate, isUnsure }) => plate === "unknown" && !isUnsure).map(({ id }) => id));
  const roads = roadsOf(snapshot, speech).map((one) => roadOf(snapshot, one, (id) => unread.has(id)));
  return {
    plan: { places, roads, groups: snapshot.groups.map(({ id }) => ({ id, name: speech.nameOf(id) })) },
    places: new Map(places.map((one) => [one.id, one])),
    roads: new Map(roads.map((one) => [one.id, one])),
    isAsking: roads.some(({ arrows }) => arrows === "unknown"),
  };
}

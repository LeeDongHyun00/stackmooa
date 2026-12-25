import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import type { Fonts, MapContent } from "./layout.ts";
import type { RoadContent } from "./roads.ts";

/** 904 px are left beside an opened place in a window of 1280 px. Below this the map keeps its size and its frame scrolls. Many places need more. */
const LEAST = { width: 900, height: 312, many: 8, widthOfMany: 1200, heightOfMany: 450 };
const LARGE_FROM = 2000;
const NARROW_MAP = 1000;
const SMALL_UP_TO = 1100;

export function mapContent({ nodes, groups }: HomeSnapshot, roads: readonly RoadContent[], { nameOf }: Speech): MapContent {
  return {
    places: nodes.filter((one) => one.presence !== "absent").map(({ id, kind, groupId }) => ({ id, kind, groupId, name: nameOf(id) })),
    roads: roads.map(({ id, from, to, label }) => ({ id, from, to, label })),
    groups: groups.map(({ id }) => ({ id, name: nameOf(id) })),
  };
}

export const mapSize = (places: number, width: number, height: number): { width: number; height: number } =>
  ({ width: Math.max(width, places >= LEAST.many ? LEAST.widthOfMany : LEAST.width), height: Math.max(height, places >= LEAST.many ? LEAST.heightOfMany : LEAST.height) });

/** Letters follow the window. Opening a place makes only the loudest ones smaller. */
export function fontsFor(windowWidth: number, mapWidth = windowWidth): Fonts {
  // Beside an opened place the words of a trouble must still fit between two things.
  if (mapWidth < NARROW_MAP) return { name: windowWidth <= SMALL_UP_TO ? 15 : 16, amount: windowWidth <= SMALL_UP_TO ? 13 : 14, loud: 14 };
  if (windowWidth >= LARGE_FROM) return { name: 18, amount: 16, loud: 19 };
  return windowWidth <= SMALL_UP_TO ? { name: 15, amount: 13, loud: 15 } : { name: 16, amount: 14, loud: 16 };
}

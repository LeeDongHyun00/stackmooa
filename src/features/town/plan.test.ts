import { describe, expect, test } from "vitest";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import { inkWidth, type Point } from "../flow/geometry.ts";
import { CASES } from "./cases.ts";
import { type TownWords, townWords } from "./content.ts";
import { FLAT, PLAZA, ROAD, TALL } from "./path.ts";
import { NAME_SIZE, planOf, type Room, type Spot, type TownContent, type TownPlan, wordsRoom } from "./plan.ts";

const wordsOf = (snapshot: HomeSnapshot, locale: Locale): TownWords => townWords(snapshot, withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes]));
const contentOf = (snapshot: HomeSnapshot, locale: Locale = "ko"): TownContent => wordsOf(snapshot, locale).plan;

/** What the four windows of the plan leave for the map, below the head and above the bar; beside a headline and five rows */
const WORDS = 216;
/** Height of the line that explains the "?" */
const FOOT = 30;
const ROOMS = [[960, 464], [960, 528], [1260, 548], [1280, 688], [1900, 900]] as const;
/** As the map itself does it: first the width of the words, then the room around them */
const roomOf = (content: TownContent, [width, full]: (typeof ROOMS)[number], isAsking = false): Room => {
  const height = full - (isAsking ? FOOT : 0);
  return { width, height, words: { width: wordsRoom(content, width, height), height: WORDS } };
};
const seen = new Set<string>();
const CONTENTS = TESTED.flatMap(({ id, steps }) => steps.flatMap((step, i) => (["ko", "en"] as const).flatMap((locale) => {
  const { plan: content, isAsking } = wordsOf(homeOf(step), locale);
  const key = JSON.stringify([isAsking, content.places.map(({ id: place, name }) => [place, name]), content.roads.map((one) => one.id)]);
  if (seen.has(key)) return [];
  seen.add(key);
  return [{ name: `${id} ${i + 1} ${locale}`, content, isAsking }];
}))).concat(["normal", "all-places"].map((id) => {
  const { plan: content, isAsking } = wordsOf(CASES["shared"]!(homeOf(stepOf(id, 0))), "en");
  return { name: `${id} with all roads`, content, isAsking };
}));
const PLANS = CONTENTS.flatMap(({ name, content, isAsking }) => ROOMS.map((size) => {
  const room = roomOf(content, size, isAsking);
  return { name: `${name} ${size.join("x")}`, room, plan: planOf(content, room) };
}));

interface Box { left: number; right: number; top: number; bottom: number }
const thing = ({ x, y }: Spot, R: number): Box => ({ left: x - 0.85 * R, right: x + 0.85 * R, top: y - TALL * R, bottom: y });
const plate = ({ x, y }: Spot, R: number): Box => ({ left: x - PLAZA * R, right: x + PLAZA * R, top: y - PLAZA * R * FLAT, bottom: y + PLAZA * R * FLAT });
const label = ({ x, y, name, nameWidth, nameHeight }: Spot, R: number): Box => {
  const half = Math.min(nameWidth, inkWidth(name, NAME_SIZE) + 34) / 2;
  return { left: x - half, right: x + half, top: y + PLAZA * R * FLAT, bottom: y + PLAZA * R * FLAT + nameHeight };
};
const meet = (a: Box, b: Box): boolean => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
const boxesOf = ({ spots, R }: TownPlan): { id: string; box: Box }[] => spots.flatMap((one) => [thing, plate, label].map((of) => ({ id: one.id, box: of(one, R) })));
const piecesOf = (line: readonly Point[]): [Point, Point][] => line.slice(1).map((point, i) => [line[i]!, point]);

const wrongOf = (find: (one: (typeof PLANS)[number]) => string[]): string[] => PLANS.flatMap((one) => find(one).map((what) => `${one.name}: ${what}`));

describe("the plan of the town", () => {
  test("every service has room beside the words, in every window and both languages", () => {
    expect(wrongOf(({ plan }) => (plan.fits ? [] : ["has no room"]))).toEqual([]);
  });

  test("a sentence has room on every map", () => {
    expect(wrongOf(({ room }) => (room.words.width >= Math.min(400, room.width * 0.42) ? [] : [`${room.words.width}`]))).toEqual([]);
  });

  test("nothing leaves the window, and no thing, plate or name lies on another place", () => {
    expect(wrongOf(({ plan, room }) => {
      const boxes = boxesOf(plan);
      const out = boxes.filter(({ box }) => box.left < 0 || box.top < 0 || box.right > room.width || box.bottom > room.height).map(({ id }) => `${id} leaves`);
      return [...out, ...boxes.flatMap((a) => boxes.filter((b) => a.id < b.id && meet(a.box, b.box)).map((b) => `${a.id} meets ${b.id}`))];
    })).toEqual([]);
  });

  test("the words lie on no place, no road and no ground of a provider", () => {
    expect(wrongOf(({ plan, room }) => {
      const words = { left: 0, right: room.words.width, top: 0, bottom: room.words.height };
      const half = (ROAD * plan.R) / 2;
      const roads = plan.roads.flatMap(({ id, line }) => piecesOf(line).map(([[ax, ay], [bx, by]]) => ({ id, box: { left: Math.min(ax, bx) - half, right: Math.max(ax, bx) + half, top: Math.min(ay, by) - half * FLAT, bottom: Math.max(ay, by) + half * FLAT } })));
      const fields = plan.fields.flatMap(({ id, left, right, top, bottom, wing }) => [{ id, box: { left, right, top, bottom } }, ...(wing ? [{ id, box: { ...wing, right: left, top } }] : [])]);
      return [...boxesOf(plan), ...roads, ...fields].filter(({ box }) => meet(box, words)).map(({ id }) => `${id} is under the words`);
    })).toEqual([]);
  });

  test("roads are level or upright, and pass no place that they do not lead to", () => {
    expect(wrongOf(({ plan }) => plan.roads.flatMap(({ id, from, to, line }) => piecesOf(line).flatMap(([a, b]) => {
      const slanted = Math.abs(a[0] - b[0]) > 0.5 && Math.abs(a[1] - b[1]) > 0.5 ? [`${id} is slanted`] : [];
      const crossed = plan.spots.filter((one) => one.id !== from && one.id !== to && meet({ left: Math.min(a[0], b[0]), right: Math.max(a[0], b[0]) + 1, top: Math.min(a[1], b[1]), bottom: Math.max(a[1], b[1]) + 1 }, plate(one, plan.R)));
      return [...slanted, ...crossed.map((one) => `${id} crosses ${one.id}`)];
    })))).toEqual([]);
  });

  test("a sign stands on its own road, between the plates", () => {
    expect(wrongOf(({ plan }) => plan.roads.flatMap(({ id, sign, line }) => {
      const [[ax, ay], [bx, by]] = sign;
      const isOn = piecesOf(line).some(([[px, py], [qx, qy]]) => [[ax, ay], [bx, by]].every(([x, y]) => x! >= Math.min(px, qx) - 1 && x! <= Math.max(px, qx) + 1 && y! >= Math.min(py, qy) - 1 && y! <= Math.max(py, qy) + 1));
      const middle = { left: (ax + bx) / 2, right: (ax + bx) / 2 + 1, top: (ay + by) / 2, bottom: (ay + by) / 2 + 1 };
      return [...(isOn ? [] : [`${id} has its sign beside the road`]), ...plan.spots.filter((one) => meet(middle, plate(one, plan.R))).map((one) => `the sign of ${id} lies on ${one.id}`)];
    }))).toEqual([]);
  });

  test("functions that ask the login join the street with a riser, and those at the edge go by the fork", () => {
    const content = contentOf(homeOf(stepOf("all-places", 0)));
    const plan = planOf({ ...content, roads: [...content.roads, { id: "riser", from: "functions@r1", to: "auth@r2" }] }, roomOf(content, ROOMS[3]));
    const lineOf = (id: string): Point[] => plan.roads.find((one) => one.id === id)!.line;
    const [functions, edge] = ["functions@r1", "edge_functions@r2"].map((id) => plan.spots.find((one) => one.id === id)!);
    expect(lineOf("riser")[1]![0]).toBe(functions!.x);
    expect(lineOf("riser")[1]![1]).toBeLessThan(functions!.y);
    expect(lineOf("edge_functions@r2>data_api@r2")[1]![1]).toBe(edge!.y);
  });

  test("more places than anyone has today still stand apart", () => {
    const content = contentOf(homeOf(stepOf("all-places", 0)));
    const more = ["one", "two"].map((id) => ({ id, kind: `supabase.${id}`, groupId: "supabase@r2", name: id }));
    const plan = planOf({ ...content, places: [...content.places, ...more] }, { width: 1280, height: 800, words: { width: 400, height: 100 } });
    const boxes = boxesOf(plan);
    expect(plan.spots).toHaveLength(content.places.length + 2);
    expect(boxes.flatMap((a) => boxes.filter((b) => a.id < b.id && meet(a.box, b.box)))).toEqual([]);
  });

  test("a name too long for one line gets two, and the rows make room", () => {
    const content = contentOf(homeOf(stepOf("small-site", 0)));
    const long = { ...content, places: content.places.map((one) => ({ ...one, name: "A name that nobody would give a place" })) };
    const plan = planOf(long, roomOf(long, ROOMS[0]));
    expect(plan.spots.every(({ nameHeight }) => nameHeight > 30)).toBe(true);
    expect(plan.fits).toBe(true);
  });
});

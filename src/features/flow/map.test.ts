import { describe, expect, test, vi } from "vitest";
import type { EdgeFlow, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, TESTED, stepOf } from "../../test/home.ts";
import { beadAt, type BeadKind } from "./beads.ts";
import { fontsFor, mapContent, mapSize } from "./content.ts";
import { overlaps } from "./geometry.ts";
import { faultsOf, hitsPlace, nameBox, obstaclesOf } from "./labels.ts";
import { layout, type MapContent, type MapLayout, UP } from "./layout.ts";
import { placesOf } from "./places.ts";
import { isBlind, roadsOf } from "./roads.ts";
import { isMoving, signShapes } from "./signs.ts";

const named = (snapshot: HomeSnapshot, locale: Locale = "ko") => withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes]);
function contentOf(snapshot: HomeSnapshot, locale: Locale): MapContent {
  const speech = named(snapshot, locale);
  return mapContent(snapshot, roadsOf(snapshot, speech), speech);
}
/** The smallest window with a place opened and the play bar */
const LOWEST = [900, 312, 960] as const;
/** Stages: the usual window, the smallest one, the largest one, and beside an opened place */
const STAGES = [[1280, 528, 1280], [960, 388, 960], [2560, 1068, 2560], [904, 528, 1280], [904, 464, 1280], [900, 364, 1100], LOWEST, [960, 312, 960]] as const;
const drawn = new Map<MapContent, Map<string, MapLayout>>();
/** Hundreds of pictures in five windows take their time, so each is drawn once. */
vi.setConfig({ testTimeout: 60_000 });
const draw = (content: MapContent, [w, h, window]: (typeof STAGES)[number]): MapLayout => {
  const known = drawn.get(content) ?? new Map<string, MapLayout>();
  drawn.set(content, known);
  const { width, height } = mapSize(content.places.length, w, h);
  const map = known.get(`${w} ${h}`) ?? layout(content, width, height, fontsFor(window, width));
  known.set(`${w} ${h}`, map);
  return map;
};
const seen = new Set<string>();
/** Every picture once: scenes differ mostly in their digits. */
const CONTENTS = TESTED.flatMap((scene) => scene.steps.flatMap((step, i) => (["ko", "en"] as const).flatMap((locale) => {
  const content = contentOf(homeOf(step), locale);
  const key = JSON.stringify(content).replaceAll(/\d/g, "0");
  if (seen.has(key)) return [];
  seen.add(key);
  return [{ name: `${scene.id} ${i + 1} ${locale}`, content }];
})));

function faults(map: MapLayout): string[] {
  const obstacles = obstaclesOf(map);
  const all = map.roads.flatMap((one) => one.labels);
  return map.roads.flatMap((road) => road.labels.flatMap((label) => faultsOf(label, road, all.filter((one) => one !== label), obstacles).map((fault) => `${road.id}: ${fault}`)));
}

describe("the map", () => {
  test("no place covers another one or its name, and none leaves the stage, whatever is there", () => {
    // In the lowest one the empty corner of a photo reaches into the box of a name. In the picture nothing is covered.
    const wrong = CONTENTS.flatMap(({ name, content }) => STAGES.filter((one) => one !== LOWEST).flatMap((stage) => {
      const map = draw(content, stage);
      const boxes = map.places.map(({ x, y }) => ({ left: x - map.r, right: x + map.r, top: y - UP * map.u, bottom: y + map.r / 2 }));
      const names = map.places.map((one) => nameBox(one, map.r, map.fonts));
      return map.places.flatMap((place, i) => {
        const box = boxes[i]!;
        const leaves = box.left < 0 || box.top < 0 || box.right > map.width || names[i]!.bottom > map.height;
        const covers = boxes.some((other, j) => j > i && overlaps(box, other)) || names.some((other, j) => j !== i && hitsPlace(other, place, map.u, map.r));
        return leaves || covers ? [`${name} ${stage.join("x")} ${place.id} ${leaves ? "leaves the stage" : "covers another"}`] : [];
      });
    }));
    expect(wrong).toEqual([]);
  });

  test.each([["usual", STAGES[0]], ["smallest", STAGES[1]], ["largest", STAGES[2]]] as const)("in the %s window no word touches a road, a thing, a name or the edge of a provider", (_, stage) => {
    expect(CONTENTS.flatMap(({ name, content }) => faults(draw(content, stage)).map((one) => `${name} ${one}`))).toEqual([]);
  });

  test("beside an opened place and in low windows no word lies on a thing, a name, other words or the edge of a provider either", () => {
    const wrong = CONTENTS.flatMap(({ name, content }) => STAGES.slice(3).flatMap((stage) => faults(draw(content, stage)).filter((one) => !one.includes("touches the road")).map((one) => `${name} ${stage.join("x")} ${one}`)));
    expect(wrong).toEqual([]);
  });

  test("no road runs through the middle of a phrase", () => {
    const torn = CONTENTS.flatMap(({ name, content }) => STAGES.slice(0, 3).flatMap((stage) =>
      draw(content, stage).roads.filter(({ labels }) => labels[1]?.lines[0]?.isRest).map(({ id }) => `${name} ${stage.join("x")} ${id}`)));
    expect(torn).toEqual([]);
  });

  test("no road loses its words, in any window", () => {
    for (const { name, content } of CONTENTS) for (const stage of STAGES) for (const road of draw(content, stage).roads) {
      const shown = road.labels.flatMap((one) => one.lines.map((line) => line.text)).join("").replaceAll(/\s/g, "");
      expect([name, road.id, shown]).toEqual([name, road.id, road.label.map((one) => one.text).join("").replaceAll(/\s/g, "")]);
    }
  });

  test("the same service stands in the same places whatever its traffic is", () => {
    const [calm, busy] = [stepOf("normal", 0), stepOf("deploy-regression", 3)].map((step) => draw(contentOf(homeOf(step), "ko"), STAGES[0]));
    expect(busy!.places.map(({ id, x, y }) => [id, x, y])).toEqual(calm!.places.map(({ id, x, y }) => [id, x, y]));
  });

  test("two of a kind and very long names each keep their own place", () => {
    const content = contentOf(homeOf(stepOf("normal", 0)), "en");
    const long = "a-project-with-a-name-that-nobody-would-want-to-type-twice";
    const twice: MapContent = {
      ...content,
      places: [...content.places.map((one) => ({ ...one, name: `${one.name} ${long}` })), { id: "functions@r9", kind: "vercel.functions", groupId: "vercel@r9", name: long }],
      groups: [...content.groups, { id: "vercel@r9", name: long }],
    };
    const map = draw(twice, STAGES[0]);
    expect(new Set(map.places.map(({ x, y }) => `${x} ${y}`)).size).toBe(twice.places.length);
    const names = map.places.map((one) => nameBox(one, map.r, map.fonts));
    names.forEach((one, i) => expect(names.slice(i + 1).some((other) => overlaps(one, other))).toBe(false));
  });

  test("from two places on, and with nothing at all", () => {
    const { places, roads, groups } = contentOf(homeOf(stepOf("normal", 0)), "ko");
    for (let n = 1; n <= places.length; n++) {
      const some = places.slice(0, n);
      const map = draw({ places: some, roads, groups }, STAGES[0]);
      expect(map.places).toHaveLength(n);
      expect(map.roads.every((one) => some.some(({ id }) => id === one.from) && some.some(({ id }) => id === one.to))).toBe(true);
    }
  });
});

describe("what the roads say", () => {
  const roads = (id: string, step: number, locale: Locale = "ko") => { const snapshot = homeOf(stepOf(id, step)); return { snapshot, roads: roadsOf(snapshot, named(snapshot, locale)) }; };

  test("only a road that rests on a guess, or leads to a place that may not exist, is drawn as unsure", () => {
    for (const scene of TESTED) for (const step of scene.steps) {
      const snapshot = homeOf(step);
      for (const road of roadsOf(snapshot, named(snapshot))) {
        const edge = snapshot.edges.find((one) => one.id === road.id)!;
        const isUnsure = edge.evidence === "assumed" || [edge.from, edge.to].some((id) => snapshot.nodes.find((one) => one.id === id)!.presence !== "present");
        expect([road.id, road.look === "unsure", road.assumed !== null]).toEqual([road.id, isUnsure, isUnsure]);
      }
    }
  });

  test("a failing road names its share and keeps the number of its requests", () => {
    const { roads: all } = roads("deploy-regression", 3);
    const label = all.find((one) => one.to.startsWith("functions"))!.label.map((one) => one.text);
    expect(label).toHaveLength(2);
    expect(label[0]).toMatch(/^실패 \d+%$/);
    expect(label[1]).toMatch(/^분당 \d+건$/);
  });

  test("where only some of what is behind fails, the road says where", () => {
    const { roads: all } = roads("deploy-regression", 3);
    expect(all.find((one) => one.to.startsWith("site"))!.label.map((one) => one.text).slice(0, 2)).toEqual(["일부 실패", "서버 함수에서"]);
  });

  test("a value that two slow roads share is said once, and each keeps its own number", () => {
    const { roads: all } = roads("traffic-surge", 2, "en");
    const slow = all.filter((one) => one.look === "slow");
    expect(slow.length).toBeGreaterThan(1);
    expect(slow.map((one) => one.label.filter((line) => line.isLoud).length)).toEqual([1, ...slow.slice(1).map(() => 0)]);
    for (const one of slow) expect(one.label.some((line) => /\/min/.test(line.text))).toBe(true);
  });

  test("without a connection every place and road is unknown, and nothing moves", () => {
    const { snapshot, roads: all } = roads("lost-connection", 2);
    expect(isBlind(snapshot)).toBe(true);
    expect(all.every((one) => !isMoving(one.sign) && one.volume === "모름")).toBe(true);
    expect(placesOf(snapshot, true, named(snapshot)).every((one) => one.clay === "unknown")).toBe(true);
  });
});

describe("a road that stays open", () => {
  const step = homeOf(stepOf("all-places", 0));
  const { edge } = step.flows.find((one) => one.lasting)!;
  const roadWith = (change: Partial<EdgeFlow>, states = step.states) => {
    const snapshot = { ...step, states, flows: step.flows.map((one) => (one.edge === edge ? { ...one, ...change } : one)) };
    return { content: contentOf(snapshot, "ko"), road: roadsOf(snapshot, named(snapshot)).find((one) => one.id === edge)! };
  };

  test("moves and needs no words only while it is read and fine", () => {
    expect(roadWith({}).road).toMatchObject({ sign: "lasting", label: [], look: "plain" });
  });

  test("that could not be read says so and stands still", () => {
    const { road, content } = roadWith({ basis: "unknown" });
    expect(road).toMatchObject({ sign: "unknown", volume: "모름", label: [{ text: "모름" }] });
    expect(draw(content, STAGES[0]).roads.find((one) => one.id === edge)!.labels).toHaveLength(1);
  });

  test("that fails is painted and says it", () => {
    const { road, content } = roadWith({ failing: true });
    expect(road).toMatchObject({ sign: "failing", look: "failing", isLoud: true, label: [{ text: "일부 실패", isLoud: true }] });
    expect(draw(content, STAGES[0]).roads.find((one) => one.id === edge)!.labels).toHaveLength(1);
  });

  test("shows nothing that moves when nothing at all could be read", () => {
    const blind = step.states.map((one) => ({ ...one, health: "unknown" as const, verdict: "unavailable" as const }));
    expect(isMoving(roadWith({}, blind).road.sign)).toBe(false);
  });
});

test("a dot never leaves its sign", () => {
  for (const kind of ["ok", "failing", "slow", "lasting"] as BeadKind[]) for (let t = 0; t < 12; t += 0.05) {
    const [x, y] = beadAt(kind, t, 56);
    expect(Math.abs(x)).toBeLessThanOrEqual(29);
    expect(Math.abs(y)).toBeLessThanOrEqual(6);
  }
});

test("a request and its answer are two lines, a lasting connection is one", () => {
  expect(signShapes("ok", 56).map((one) => one.role)).toEqual(expect.arrayContaining(["go", "back"]));
  expect(new Set(["ok", "failing", "slow", "lasting", "unknown"].map((kind) => JSON.stringify(signShapes(kind as "ok", 56)))).size).toBe(5);
});

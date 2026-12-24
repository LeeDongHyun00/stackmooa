import { expect, test } from "vitest";
import { speechFor } from "../../i18n/texts.ts";
import { DEMOS, homeOf } from "../../test/home.ts";
import { boxAt, clearance, markOn, placeLabels, widthOf } from "./labels.ts";
import { BED, BED_SIDE, overlaps, placeStones, STONE_SIDE } from "./layout.ts";
import { mapOf, smallFont } from "./map.ts";

// 창 960×640, 1280×800, 1600×1000의 흐름도, 가장 작은 그림, 넓지만 낮은 그림
const SIZES = [[540, 400], [554, 402], [760, 542], [1000, 740], [784, 400], [784, 420], [992, 440]] as const;
const cases = DEMOS.flatMap((demo) => demo.steps.flatMap((step, i) => (["ko", "en"] as const).map((locale) => ({ name: `${demo.id} ${i + 1} ${locale}`, step, locale }))));

test.each(cases)("$name: 요청 수 글자가 물길의 바닥, 돌, 표시, 다른 글자에 닿지 않는다", ({ step, locale }) => {
  for (const [width, height] of SIZES) {
    const { layout, routes, volumes, stones } = mapOf(homeOf(step), width, height, speechFor(locale));
    const boxes = volumes.map(({ at, text }) => boxAt(at, widthOf(text, smallFont(width))));
    boxes.forEach((box, i) => {
      const where = `${width}×${height} ${volumes[i]!.edge}`;
      expect(clearance(box, routes.map((route) => route.points)), where).toBeGreaterThan(BED.rim / 2 + BED_SIDE);
      expect([...[...layout.stones.values()].map((stone) => ({ ...stone, bottom: stone.bottom + STONE_SIDE })), ...stones.filter(({ look }) => look.mark !== null).map((stone) => markOn(stone.box)), ...boxes.slice(i + 1)].some((other) => overlaps(box, other)), where).toBe(false);
      expect(box.left >= 0 && box.right <= layout.width && box.top >= 0 && box.bottom <= layout.height, where).toBe(true);
    });
  }
});

test("표시가 가장 좋은 자리를 차지하면 글자가 비켜난다", () => {
  const layout = placeStones(784, 598, []);
  const points = Array.from({ length: 121 }, (_, i) => [100 + i * 4, 300] as const);
  const spotWith = (marks: Parameters<typeof placeLabels>[4]) => boxAt(placeLabels([{ id: "a", width: 60, points }], [points], layout, [], marks).get("a")!, 60);
  const best = spotWith([]);
  expect(overlaps(spotWith([best]), best)).toBe(false);
});

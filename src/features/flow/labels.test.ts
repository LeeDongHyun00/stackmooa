import { expect, test } from "vitest";
import { speechFor } from "../../i18n/texts.ts";
import { DEMOS, homeOf } from "../../test/home.ts";
import { boxAt, clearance, widthOf } from "./labels.ts";
import { BED, overlaps, STONE_SIDE } from "./layout.ts";
import { mapOf, smallFont } from "./map.ts";

// 창 960×640, 1280×800, 1600×1000의 흐름도, 가장 작은 그림, 넓지만 낮은 그림
const SIZES = [[540, 340], [564, 470], [784, 598], [992, 782], [784, 340], [784, 420], [992, 440]] as const;
const cases = DEMOS.flatMap((demo) => demo.steps.flatMap((step, i) => (["ko", "en"] as const).map((locale) => ({ name: `${demo.id} ${i + 1} ${locale}`, step, locale }))));

test.each(cases)("$name: 요청 수 글자가 물길의 바닥, 돌, 다른 글자에 닿지 않는다", ({ step, locale }) => {
  for (const [width, height] of SIZES) {
    const { layout, routes, volumes } = mapOf(homeOf(step), width, height, speechFor(locale));
    const boxes = volumes.map(({ at, text }) => boxAt(at, widthOf(text, smallFont(width))));
    boxes.forEach((box, i) => {
      const where = `${width}×${height} ${volumes[i]!.edge}`;
      expect(clearance(box, routes.map((route) => route.points)), where).toBeGreaterThan(BED.rim / 2 + 1);
      expect([...[...layout.stones.values()].map((stone) => ({ ...stone, bottom: stone.bottom + STONE_SIDE })), ...boxes.slice(i + 1)].some((other) => overlaps(box, other)), where).toBe(false);
      expect(box.left >= 0 && box.right <= layout.width && box.top >= 0 && box.bottom <= layout.height, where).toBe(true);
    });
  }
});

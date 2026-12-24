import { describe, expect, test } from "vitest";
import type { FlowNode } from "../../../docs/stage1/contracts/ingest.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { type Box, curveBetween, drawn, LEAST, overlaps, placeStones, sample, STONE_SIDE } from "./layout.ts";

const { nodes, edges } = homeOf(stepOf("normal", 0));
const SIZES = [[0, 0], [540, 340], [564, 476], [700, 340], [700, 500], [784, 340], [784, 420], [784, 604], [1000, 340], [1000, 440], [1000, 800], [1400, 1100]] as const;
const node = (id: string, kind: string, presence: FlowNode["presence"] = "present"): FlowNode => ({ id, kind: kind as FlowNode["kind"], groupId: null, label: { text: id }, presence });

describe("돌의 자리", () => {
  test.each(SIZES)("%i×%i에서 돌이 서로 겹치지 않고 그림 밖으로 나가지 않는다", (width, height) => {
    const layout = placeStones(width, height, nodes);
    const boxes = [...layout.stones.values()];
    expect(boxes).toHaveLength(drawn(nodes).length);
    boxes.forEach((box, i) => {
      expect(box.left).toBeGreaterThanOrEqual(0);
      expect(box.top).toBeGreaterThanOrEqual(0);
      expect(box.right).toBeLessThanOrEqual(layout.width);
      expect(box.bottom).toBeLessThanOrEqual(layout.height);
      boxes.slice(i + 1).forEach((other) => expect(overlaps({ ...box, bottom: box.bottom + STONE_SIDE }, other)).toBe(false));
    });
  });

  test("큰 돌을 쓸 때 데이터베이스로 모이는 길에 굽을 자리를 남긴다", () => {
    const by = Object.fromEntries(nodes.map(({ id, kind }) => [kind, id]));
    for (const [width, height, room] of [[700, 500, 66], [784, 604, 66], [940, 600, 84], [1000, 800, 84]] as const) {
      const { stones } = placeStones(width, height, nodes);
      expect(stones.get(by["supabase.database"]!)!.left - stones.get(by["supabase.auth"]!)!.right, `${width}×${height}`).toBeGreaterThanOrEqual(room - 0.01);
    }
  });

  test("아주 좁으면 돌을 줄이지 않고 그림을 틀보다 크게 그린다", () => {
    expect(placeStones(200, 100, nodes)).toMatchObject(LEAST);
  });

  test("없는 돌은 그리지 않고, 모르는 종류는 빈 곳에 놓는다", () => {
    const more = [...nodes.filter((one) => one.presence !== "absent"), node("a", "supabase.realtime"), node("b", "later.kind", "unknown"), node("c", "supabase.edge_functions", "absent")];
    const { stones } = placeStones(784, 604, more);
    expect(stones.has("a") && stones.has("b")).toBe(true);
    expect(stones.has("c")).toBe(false);
    const boxes = [...stones.values()];
    boxes.forEach((box, i) => boxes.slice(i + 1).forEach((other) => expect(overlaps(box, other)).toBe(false)));
  });

  test("이름이 있는 묶음만 제 돌을 모두 품는다", () => {
    const { stones, zones } = placeStones(784, 604, nodes);
    for (const { id, groupId } of drawn(nodes)) {
      const provider = groupId?.split("@")[0];
      if (provider !== "vercel" && provider !== "supabase") continue;
      const [zone, stone] = [zones[provider].box, stones.get(id)!];
      expect(stone.left >= zone.left && stone.right <= zone.right && stone.top >= zone.top && stone.bottom <= zone.bottom).toBe(true);
    }
  });
});

describe("물길", () => {
  const touches = ([x, y]: readonly [number, number], box: Box): boolean => x >= box.left - 0.01 && x <= box.right + 0.01 && y >= box.top - 0.01 && y <= box.bottom + 0.01;

  test("모든 길이 떠나는 돌의 가장자리에서 닿는 돌의 가장자리까지 간다", () => {
    const layout = placeStones(784, 604, nodes);
    for (const demo of DEMOS) for (const { from, to } of demo.steps[0]!.expected.edges) {
      const curve = curveBetween(layout, from, to)!;
      expect(touches(curve[0], layout.stones.get(from)!)).toBe(true);
      expect(touches(curve[3], layout.stones.get(to)!)).toBe(true);
    }
  });

  test("그리지 않은 돌로 가는 길은 없다", () => {
    expect(curveBetween(placeStones(784, 604, nodes), "client", "none")).toBeNull();
    expect(edges.length).toBeGreaterThan(0);
  });

  test("길 위의 점은 고른 간격으로 뽑는다", () => {
    const { points, length } = sample([[0, 0], [10, 0], [200, 0], [300, 0]]);
    expect(length).toBeCloseTo(300, 1);
    const gaps = points.slice(1).map(([x], i) => x - points[i]![0]);
    expect(Math.max(...gaps) - Math.min(...gaps)).toBeLessThan(0.1);
    expect(points.at(-1)).toEqual([300, 0]);
  });
});

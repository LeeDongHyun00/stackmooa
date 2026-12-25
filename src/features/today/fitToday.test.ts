import { expect, test } from "vitest";
import type { TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { fitting, leavingOrder } from "./fitToday.ts";

const [sample] = homeOf(stepOf("normal", 1)).timeline;
/** The newest first, as in the snapshot */
const events = (["info", "critical", "info", "warning", "info"] as const).map((severity, i): TimelineEntry => ({ ...sample!, id: String(i), severity }));
const shown = (room: number): string[] => [...fitting(events, () => 100, room, 50)];

test("the least serious leave first, of those the oldest, and the newest of all goes last", () => {
  expect(leavingOrder(events)).toEqual(["4", "2", "3", "1", "0"]);
  expect(leavingOrder([])).toEqual([]);
});

test("room for the count is kept as soon as something is hidden", () => {
  expect(shown(500)).toHaveLength(5);
  expect(shown(499)).toEqual(["0", "1", "2", "3"]);
  expect(shown(449)).toEqual(["0", "1", "3"]);
});

test("room for the count is also kept when events were left out before anything was measured", () => {
  expect([...fitting(events, () => 100, 549, 50, 3)]).toHaveLength(4);
  expect([...fitting(events, () => 100, 550, 50, 3)]).toHaveLength(5);
});

test("the newest event stays, however little room there is", () => {
  expect(shown(10)).toEqual(["0"]);
});

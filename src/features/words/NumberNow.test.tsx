import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { SpeechContext, speechFor } from "../../i18n/texts.ts";
import type { HourBar } from "./now.ts";
import { NumberNow } from "./NumberNow.tsx";

/** What is drawn for each cell, and how high */
function drawn(bars: HourBar[]): [string, number][][] {
  const now = { value: "2%", label: "Error rate", counts: null, before: null, bars };
  const { container } = render(<SpeechContext value={speechFor("en")}><NumberNow now={now} tone="critical" /></SpeechContext>);
  return [...container.querySelectorAll("svg g")].map((cell) => [...cell.querySelectorAll("rect")].map((one) => [one.dataset["look"]!, Number(one.getAttribute("height"))]));
}
const bar = (kind: HourBar["kind"], requests = 0, failed = 0): HourBar => ({ kind, requests, failed });

test("a quiet minute, one that is not read yet, a lost one and one with unknown failures all look different", () => {
  const looks = drawn([bar("read", 9, 1), bar("read"), bar("later"), bar("lost"), bar("unsure", 5)]).map((cell) => cell.map(([look]) => look));
  expect(looks).toEqual([["fine", "failed"], ["quiet"], [], ["lost"], ["unsure"]]);
});

test("one failure among hundreds can be seen, and a minute in which all failed is red alone", () => {
  const [rare, all] = drawn([bar("read", 400, 1), bar("read", 3, 3)]);
  expect(rare!.find(([look]) => look === "failed")![1]).toBeGreaterThanOrEqual(4);
  expect(rare!.reduce((sum, [, high]) => sum + high, 0)).toBeLessThanOrEqual(44);
  expect(all!.map(([look]) => look)).toEqual(["failed"]);
});

test("ears get the numbers, and hear when something is missing", () => {
  drawn([bar("read", 400, 1), bar("read", 3, 3)]);
  expect(screen.getByRole("figure", { name: "Last hour: 4 of 403 requests failed." })).toBeTruthy();
  drawn([bar("read", 4, 1), bar("unsure", 3)]);
  expect(screen.getByRole("figure", { name: "Last hour: 1 of 4 requests failed. Some of that time could not be checked." })).toBeTruthy();
});

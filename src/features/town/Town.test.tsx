import { act, fireEvent, render, screen } from "@testing-library/react";
import { readdirSync, readFileSync } from "node:fs";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { Provider } from "../../../docs/stage1/contracts/ingest.ts";
import { type HomeSnapshot, TONES } from "../../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../../i18n/texts.ts";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import type { Opened } from "../sheet/opened.ts";
import { type Arrival, lastsMs } from "./arrival.ts";
import { CASES } from "./cases.ts";
import { townWords } from "./content.ts";
import { Outline } from "./Outline.tsx";
import { thingOf } from "./things.ts";
import { Town } from "./Town.tsx";

const picture = (snapshot: HomeSnapshot, onOpen: (target: Opened) => void = () => undefined, locale: "ko" | "en" = "ko") => (
  <SpeechContext value={withNames(speechFor(locale), [...snapshot.groups, ...snapshot.nodes])}>
    <Town snapshot={snapshot} opened={null} onOpen={onOpen}><h1>words</h1></Town>
  </SpeechContext>
);
const all = <One extends Element = Element>(selector: string): One[] => [...document.querySelectorAll<One>(selector)];
const scene = (id: string, step = 1): HomeSnapshot => homeOf(stepOf(id, step - 1));

/** One minute later: every place was read once more */
function minuteLater(home: HomeSnapshot): HomeSnapshot {
  const later = (time: string): string => new Date(Date.parse(time) + 60_000).toISOString();
  const hours = home.glance.hours.map((hour) => ({ ...hour, start: later(hour.start), readTo: later(hour.readTo), requests: [...hour.requests.slice(1), 9], failed: [...hour.failed.slice(1), 0] }));
  return { ...home, asOf: later(home.asOf), glance: { ...home.glance, hours } };
}

describe("what can be opened", () => {
  test("every place, road and provider is a button with a name of its own, in every scene and both languages", () => {
    for (const { id, steps } of TESTED) {
      for (const step of steps) {
        for (const locale of ["ko", "en"] as const) {
          const home = homeOf(step);
          const { unmount } = render(picture(home, undefined, locale));
          const present = home.nodes.filter(({ presence }) => presence !== "absent");
          expect(all(".town-place"), id).toHaveLength(present.length);
          for (const one of all("button:not([aria-hidden]), [role=button]")) {
            expect(one.getAttribute("aria-label")?.trim(), `${id} ${one.className}`).toBeTruthy();
            expect((one as HTMLElement).tabIndex).toBe(0);
          }
          unmount();
        }
      }
    }
  }, 60_000);

  test("a road opens with Enter and with the space bar, a place and a provider when pressed", () => {
    const onOpen = vi.fn();
    const home = scene("normal");
    render(picture(home, onOpen));
    const road = all(".town-hits [role=button]")[0]!;
    fireEvent.keyDown(road, { key: "Enter" });
    fireEvent.keyDown(road, { key: " " });
    fireEvent.keyDown(road, { key: "a" });
    expect(onOpen.mock.calls.map(([target]) => (target as Opened).kind)).toEqual(["road", "road"]);
    fireEvent.click(all(".town-place")[0]!);
    fireEvent.click(all(".town-field-name")[0]!);
    expect(onOpen).toHaveBeenCalledWith({ kind: "place", id: expect.any(String) });
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "group", id: expect.any(String) });
  });

  test("what is pointed at tells its numbers, and stops when left", () => {
    render(picture(scene("normal")));
    const road = all(".town-hits [role=button]")[1]!;
    fireEvent.focus(road);
    expect(document.querySelector(".town-told")?.textContent).toMatch(/\d/);
    fireEvent.blur(road);
    expect(document.querySelector(".town-told")).toBeNull();
  });
});

describe("what the picture tells apart", () => {
  test("under a place stands only its name", () => {
    const home = scene("normal");
    render(picture(home));
    const speech = withNames(speechFor("ko"), home.nodes);
    expect(all(".town-name").map((one) => one.textContent).toSorted()).toEqual(home.nodes.filter(({ presence }) => presence !== "absent").map(({ id }) => speech.nameOf(id)).toSorted());
  });

  test("a place that may not exist is see-through, has a dotted edge and no ring", () => {
    const home = scene("places-unknown");
    const unsure = home.nodes.filter(({ presence }) => presence === "unknown");
    expect(unsure.length).toBeGreaterThan(0);
    render(picture(home));
    expect(all('.town-thing[data-unsure="true"]')).toHaveLength(unsure.length);
    expect(all(".town-maybe-edge > circle")).toHaveLength(unsure.length);
    expect(all(".town-ring")).toHaveLength(all('.town-thing[data-unsure="false"]').length - 1);
  });

  test("a place that isn't counted has a plain rim and no ticks", () => {
    const home = scene("normal");
    render(picture(home));
    const counted = home.glance.hours.length;
    expect(all(".town-ring .rim").length).toBe(all(".town-ring").length - counted);
  });

  test("the sign ? is explained where it stands, and only there", () => {
    const { unmount } = render(picture(scene("lost-connection", 2)));
    expect(all('.town-trip[data-kind="unknown"]').length).toBeGreaterThan(0);
    expect(document.querySelector(".town-foot")).not.toBeNull();
    unmount();
    render(picture(scene("normal")));
    expect(document.querySelector(".town-foot")).toBeNull();
  });

  test("a place that can't be read and has no hour differs from one that isn't counted", () => {
    const home = scene("normal");
    const place = home.glance.hours[0]!.place;
    render(picture({ ...home, glance: { ...home.glance, hours: home.glance.hours.filter((one) => one.place !== place), unread: [{ place, reason: home.glance.unread[0]?.reason ?? "timeout", since: null }] } }));
    expect(all('.rim[data-kind="lost"]')).toHaveLength(1);
    expect(all('.rim[data-kind="none"]').length).toBeGreaterThan(0);
  });

  test("where failures weren't read, the ring says so when it is pointed at", () => {
    const home = scene("normal");
    const hours = home.glance.hours.map((one) => ({ ...one, failed: one.failed.map(() => null) }));
    render(picture({ ...home, glance: { ...home.glance, hours } }));
    const names = home.nodes.filter(({ presence }) => presence !== "absent").map(({ id }) => id);
    expect(names).toContain(hours[0]!.place);
    const place = document.querySelector(`[data-focus="place ${hours[0]!.place}"]`)!;
    fireEvent.focus(place);
    const told = document.querySelector(".town-told")!.textContent;
    expect(told).toContain(speechFor("ko").t("town.failures_unknown"));
    // And a screen reader hears the same.
    expect(document.getElementById(place.getAttribute("aria-describedby")!)?.textContent).toBe(told);
  });

  test("a road in trouble is marked wherever it runs", () => {
    const seen = new Set<string>();
    for (const { id, steps } of TESTED) {
      const home = homeOf(steps[0]!);
      for (const flow of home.flows) {
        const flows = home.flows.map((one) => (one === flow ? { ...one, failing: true, perMinute: 5, errorRatio: 0.5 } : one));
        const { unmount } = render(picture({ ...home, flows }));
        const isFailing = townWords({ ...home, flows }, speechFor("ko")).roads.get(flow.edge)?.paint === "failing";
        if (isFailing) seen.add(flow.edge);
        if (isFailing) expect(all('.town-trip[data-paint="failing"]').length, `${id} ${flow.edge}`).toBeGreaterThan(0);
        unmount();
      }
    }
    expect(seen.size).toBeGreaterThan(8);
  }, 60_000);

  test("only the road that fails is crossed out, not the way to the site before it", () => {
    render(picture(scene("deploy-regression", 4)));
    expect(all('.town-trip[data-kind="failing"]')).toHaveLength(1);
  });
});

describe("roads that share their way", () => {
  const FUNCTIONS = "functions@r1>auth@r2";
  const USERS = "client>auth@r2";
  const crossed = (): (string | null)[] => all('.town-trip[data-kind="failing"]').map((one) => one.getAttribute("data-road"));
  const show = (name: string, onOpen?: (target: Opened) => void) => render(picture(CASES[name]!(scene("normal")), onOpen));

  test("whose requests fail can be seen, and is what opens", () => {
    for (const [name, expected] of [["functions", [FUNCTIONS]], ["users", [USERS]], ["both", [USERS, FUNCTIONS]]] as const) {
      const onOpen = vi.fn();
      const { unmount } = show(name, onOpen);
      expect(crossed().toSorted(), name).toEqual(expected.toSorted());
      for (const id of expected) fireEvent.click(document.querySelector(`.town-tag[data-road="${id}"]`)!);
      expect(onOpen.mock.calls.map(([target]) => (target as { id: string }).id)).toEqual([...expected]);
      unmount();
    }
  });

  test("under each sign lies the road it speaks of, and no other", () => {
    for (const id of ["normal", "all-places"]) {
      for (const [name, change] of Object.entries(CASES)) {
        const { unmount } = render(picture(change(scene(id))));
        const hits = all(".town-hits .hit").map((one) => ({ road: one.closest("[role=button]")!.getAttribute("data-focus")!.replace("road ", ""), d: one.getAttribute("d") }));
        expect(new Set(hits.map(({ d }) => d)).size, `${id} ${name}`).toBe(hits.length);
        for (const sign of all(".town-trip[data-road]")) expect(hits.map(({ road }) => road), `${id} ${name}`).toContain(sign.getAttribute("data-road"));
        unmount();
      }
    }
  });

  test("two troubles that leave on one piece have a label each", () => {
    show("two");
    expect(all(".town-tag").map((one) => one.getAttribute("data-road"))).toEqual([FUNCTIONS, "functions@r1>storage@r2"]);
  });

  test("a road that can't be counted has its ?, though others on the way can", () => {
    show("uncounted");
    expect(document.querySelector('.town-trip[data-kind="unknown"]')?.getAttribute("data-road")).toBe(FUNCTIONS);
  });

  test("no colour lies on a piece that others use too", () => {
    show("data");
    const { d } = { d: document.querySelector('.town-road.paint')!.getAttribute("d")! };
    const plate = document.querySelectorAll(".town-place")[3] as HTMLElement;
    const ends = [...d.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map(([, x]) => Number(x));
    expect(Math.max(...ends)).toBeLessThan(Number.parseFloat(plate.style.left));
  });
});

test("every tone that a headline can have has its colours", () => {
  const css = readFileSync("src/features/town/town.css", "utf8");
  for (const tone of TONES) expect(css).toMatch(new RegExp(`\\[data-tone="${tone}"\\][^{]*\\{ --ground:`));
});

describe("the way to the map", () => {
  const ring = { x: 900, y: 500, R: 40 };
  const arriving = (home: HomeSnapshot, arrival: Arrival | null): ReactElement => (
    <SpeechContext value={withNames(speechFor("ko"), [...home.groups, ...home.nodes])}>
      <Town snapshot={home} opened={null} onOpen={() => undefined} arrival={arrival}><h1>words</h1></Town>
    </SpeechContext>
  );
  const stage = (): string | null => document.querySelector(".town")!.getAttribute("data-arriving");
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  test("it waits until the window is seen, comes once, and after 400 ms stands like any other map", () => {
    const home = scene("normal");
    const { rerender, container } = render(arriving(home, null));
    const standing = container.innerHTML;
    expect(stage()).toBeNull();
    rerender(arriving(home, { ring, isFirst: false, isWaiting: true }));
    act(() => { vi.advanceTimersByTime(60_000); });
    expect(stage()).toBe("waiting");
    const now: Arrival = { ring, isFirst: false, isWaiting: false };
    rerender(arriving(home, now));
    expect(stage()).toBe("coming");
    act(() => { vi.advanceTimersByTime(lastsMs(now) + 100); });
    expect(lastsMs(now)).toBe(400);
    expect(stage()).toBeNull();
    expect(container.innerHTML.replaceAll(/ style="[^"]*"/g, "")).toBe(standing.replaceAll(/ style="[^"]*"/g, ""));
    // The same one again: a new picture doesn't start it anew.
    rerender(arriving(minuteLater(home), now));
    expect(stage()).toBeNull();
    // The window opens once more.
    rerender(arriving(home, { ...now }));
    expect(stage()).toBe("coming");
  });

  test("the first time ever it takes a second, as the styles do", () => {
    const css = readFileSync("src/features/town/arrival.css", "utf8");
    expect(lastsMs({ ring, isFirst: true, isWaiting: false })).toBe(1000);
    expect(css).toContain('[data-first="true"] { --ride: 1000ms; }');
    expect(css).toContain("[data-arriving] { --ride: 400ms; }");
    render(arriving(scene("normal"), { ring, isFirst: true, isWaiting: false }));
    act(() => { vi.advanceTimersByTime(900); });
    expect(stage()).toBe("coming");
  });

  test("every step of it ends with the whole", () => {
    const css = readFileSync("src/features/town/arrival.css", "utf8");
    const steps = [...css.matchAll(/town-\w+ calc\(([\d.]+) \* var\(--ride\)\) calc\((?:([\d.]+)|\(([\d.]+) \+ ([\d.]+) \* var\(--turn\)\)) \* var\(--ride\)\)/g)];
    expect(steps.length).toBeGreaterThan(10);
    expect(steps).toHaveLength([...css.matchAll(/town-\w+ calc\(/g)].length);
    for (const [text, lasts, after, base, turn] of steps) expect(Number(lasts) + (after ? Number(after) : Number(base) + Number(turn)), text).toBeLessThanOrEqual(1.0001);
  });

  test("the ring of the place that the small one shows is whole from the start, and all come from where that stood", () => {
    const home = scene("normal");
    render(arriving(home, { ring, isFirst: false, isWaiting: false }));
    expect(all('.town-lying[data-lead="true"] .town-ring-before')).toHaveLength(1);
    expect(all(".town-ring-before")).toHaveLength(1);
    for (const one of all<HTMLElement>(".town-lying")) {
      const [x, y] = one.style.transformOrigin.split(" ").map(Number.parseFloat);
      const [dx, dy] = one.style.getPropertyValue("--away").split(" ").map(Number.parseFloat);
      expect([x! + dx!, y! + dy!]).toEqual([expect.closeTo(ring.x, 3), expect.closeTo(ring.y, 3)]);
      // Lying it is half as high as wide. The small one stands, so it starts twice as high.
      const [wide, high] = one.style.getPropertyValue("--size").split(" ").map(Number);
      expect(high! / wide!).toBeCloseTo(2);
    }
  });

  test("one that comes while the map is still on its way begins from the start, and one that waited goes on", () => {
    const home = scene("normal");
    const first: Arrival = { ring, isFirst: true, isWaiting: false };
    const { rerender } = render(arriving(home, first));
    const taken = vi.spyOn(document.querySelector(".town")!, "removeAttribute");
    act(() => { vi.advanceTimersByTime(400); });
    rerender(arriving(home, { ...first, isFirst: false }));
    expect(taken).toHaveBeenCalledTimes(1);
    act(() => { vi.advanceTimersByTime(300); });
    expect(stage()).toBe("coming");
    // Hidden in the middle, and made ready for the next time.
    rerender(arriving(home, { ...first, isWaiting: true }));
    expect(taken).toHaveBeenCalledTimes(2);
    expect(stage()).toBe("waiting");
    rerender(arriving(home, { ...first }));
    expect(taken).toHaveBeenCalledTimes(2);
    expect(stage()).toBe("coming");
  });

  test("a map that is built anew doesn't play the same one again", () => {
    const home = scene("normal");
    const now: Arrival = { ring, isFirst: false, isWaiting: false };
    render(arriving(home, now)).unmount();
    render(arriving(home, now));
    expect(stage()).toBeNull();
  });

  test("what becomes certain on the way comes with the map, and not once more after it", () => {
    const home = scene("normal");
    const guess = { ...home, nodes: home.nodes.map((one) => (one.kind === "supabase.auth" ? { ...one, presence: "unknown" as const } : one)) };
    const now: Arrival = { ring, isFirst: false, isWaiting: false };
    const { rerender } = render(arriving(guess, null));
    rerender(arriving(home, null));
    expect(all('.town-thing[data-risen="true"]')).toHaveLength(1);
    rerender(arriving(home, now));
    act(() => { vi.advanceTimersByTime(600); });
    expect(stage()).toBeNull();
    expect(all('[data-risen="true"]')).toHaveLength(0);
  });

  test("a ring too small to be seen is none", () => {
    render(arriving(scene("normal"), { ring: { ...ring, R: 0 }, isFirst: false, isWaiting: false }));
    expect(stage()).toBeNull();
  });

  test("without a place that has a ring the map simply stands", () => {
    const home = scene("normal");
    render(arriving({ ...home, glance: { ...home.glance, ring: null } }, { ring, isFirst: false, isWaiting: true }));
    expect(stage()).toBeNull();
    expect(all(".town-ring-before")).toHaveLength(0);
  });

  test("a ring that is counted only later doesn't start the way of a window that has long been open", () => {
    const home = scene("normal");
    const now: Arrival = { ring, isFirst: false, isWaiting: false };
    const { rerender } = render(arriving({ ...home, glance: { ...home.glance, ring: null } }, now));
    rerender(arriving(home, now));
    expect(stage()).toBeNull();
  });
});

test("of two places of a kind only the one that was a guess rises", () => {
  const home = scene("normal");
  const api = home.nodes.find(({ kind }) => kind === "supabase.data_api")!;
  const withSecond = (presence: "unknown" | "present"): HomeSnapshot => ({ ...home, nodes: [...home.nodes, { ...api, id: "data_api@r9", presence }] });
  const { rerender } = render(picture(withSecond("unknown")));
  rerender(picture(minuteLater(withSecond("unknown"))));
  expect(all('[data-risen="true"]')).toHaveLength(0);
  rerender(picture(withSecond("present")));
  expect(all('.town-thing[data-risen="true"]')).toHaveLength(1);
});

describe("the map while a service is connected", () => {
  const outline = (known: HomeSnapshot | null, providers: readonly Provider[] = ["vercel", "supabase"]): ReactElement => (
    <SpeechContext value={speechFor("ko")}><Outline providers={providers} known={known} /></SpeechContext>
  );
  const solid = (): string[] => all('.town-place[data-unsure="false"] .town-name').map((one) => one.textContent);

  test("before the first key only the users are certain, and nothing can be pressed", () => {
    render(outline(null));
    expect(solid()).toEqual([speechFor("ko").t("node.client")]);
    expect(all('.town-place[data-unsure="true"]')).toHaveLength(6);
    expect(all(".town-road")).toHaveLength(0);
    expect(all(".town-trip")).toHaveLength(0);
    expect(all("button, [role=button]")).toHaveLength(0);
    for (const one of all('.town-place[data-unsure="true"]')) expect(one.querySelector(".town-ears")?.textContent).toContain(speechFor("ko").t("health.unknown"));
  });

  test("a place with trouble has its mark, and a screen reader hears it", () => {
    const home = scene("deploy-regression", 4);
    render(outline(home));
    const functions = home.nodes.find(({ kind }) => kind === "vercel.functions")!;
    const words = townWords(home, withNames(speechFor("ko"), [...home.groups, ...home.nodes])).places.get(functions.id)!;
    const place = all(".town-place").find((one) => one.querySelector(".town-ears")!.textContent.startsWith(words.name))!;
    expect(place.querySelector('.state-mark[data-tone="critical"]')).not.toBeNull();
    expect(place.querySelector(".town-ears")!.textContent).toContain(words.summary);
  });

  test("a provider stays a guess until one of its places is known, and until then the ground says nothing", () => {
    const whole = scene("normal");
    const supabase = whole.groups.find(({ provider }) => provider === "supabase")!.id;
    const { rerender } = render(outline({ ...whole, nodes: whole.nodes.filter(({ groupId }) => groupId !== supabase), edges: [] }));
    expect(all('.town-place[data-unsure="true"]')).toHaveLength(4);
    expect(all(".town-field-name")).toHaveLength(2);
    expect(document.querySelector(".town")!.getAttribute("data-tone")).toBe("starting");
    rerender(outline(whole));
    expect(document.querySelector(".town")!.getAttribute("data-tone")).toBe("calm");
  });

  test("only what somebody wants to connect is drawn", () => {
    render(outline(null, ["vercel"]));
    expect(all(".town-place")).toHaveLength(3);
  });

  test("what was read becomes real and rises once, the rest stays a guess", () => {
    const whole = scene("normal");
    const vercel = whole.groups.find(({ provider }) => provider === "vercel")!.id;
    const nodes = whole.nodes.filter(({ groupId }) => groupId === null || groupId === vercel);
    const isIn = (id: string): boolean => nodes.some((one) => one.id === id);
    const half = { ...whole, groups: whole.groups.filter(({ id }) => id === vercel), nodes, edges: whole.edges.filter(({ from, to }) => isIn(from) && isIn(to)) };
    const { rerender } = render(outline(null));
    expect(all('[data-risen="true"]')).toHaveLength(0);
    rerender(outline(half));
    expect(solid()).toHaveLength(3);
    expect(all('.town-place[data-unsure="true"]')).toHaveLength(4);
    expect(all('.town-thing[data-risen="true"]')).toHaveLength(2);
    rerender(outline(whole));
    expect(all('.town-place[data-unsure="true"]')).toHaveLength(0);
    expect(all('.town-thing[data-risen="true"]')).toHaveLength(4);
    rerender(outline(minuteLater(whole)));
    expect(all('[data-risen="true"]')).toHaveLength(0);
  });
});

test("several labels of the edge functions stand beside the street, each with a line of its own", () => {
  for (const id of ["all-places", "direct-quiet"]) {
    const home = CASES["edge"]!(scene(id));
    const { unmount } = render(picture(home));
    const labels = all<HTMLElement>('.town-tag:is([data-side="above-left"], [data-side="above-right"])');
    expect(labels, id).toHaveLength(2);
    const tops = labels.map((one) => Number.parseFloat(one.style.top));
    expect(tops[0]! - tops[1]!, id).toBeGreaterThanOrEqual(24);
    // The street is the upright piece where the sign of the users on their way up stands.
    const street = document.querySelector<HTMLElement>('.town-tag[data-side="left"]')!;
    const isLeft = labels[0]!.dataset["side"] === "above-left";
    for (const one of labels) {
      const left = Number.parseFloat(one.style.left);
      if (isLeft) expect(left, id).toBeLessThanOrEqual(Number.parseFloat(street.style.left) + 1);
      else expect(left, id).toBeGreaterThan(Number.parseFloat(street.style.left) + 16);
    }
    unmount();
  }
});

describe("what moves", () => {
  const moving = (): number => all('[data-new="true"], [data-running="true"]').length;
  test("nothing at first, then each new minute once, then nothing", () => {
    const first = scene("normal");
    const second = minuteLater(first);
    const { rerender } = render(picture(first));
    expect(moving()).toBe(0);
    rerender(picture(second));
    expect(all('.town-tick[data-new="true"]')).toHaveLength(first.glance.hours.length);
    // Every road that was counted, also those to the site and the database, which have no hour of their own.
    const still = all('.town-trip[data-running="false"]').length;
    expect(all('.town-trip[data-running="true"]').length).toBeGreaterThan(0);
    expect(still).toBe(0);
    // Where nobody came, nothing runs.
    const unused = townWords({ ...second, flows: second.flows.map((one) => ({ ...one, perMinute: 0 })) }, speechFor("ko"));
    expect([...unused.roads.values()].some(({ isCounted }) => isCounted)).toBe(false);
    // Asked again, and nothing new was read.
    rerender(picture({ ...second, asOf: minuteLater(second).asOf, glance: { ...second.glance, hours: structuredClone(second.glance.hours) } }));
    expect(moving()).toBe(0);
  });
});

test("every kind of place has a picture for every state in both themes", () => {
  expect(readdirSync("src/assets/things").toSorted()).toEqual(readdirSync("src/assets/clay").toSorted());
  for (const kind of new Set(TESTED.flatMap(({ steps }) => steps.flatMap(({ expected }) => expected.nodes.map((one) => one.kind))))) {
    for (const theme of ["light", "dark"] as const) for (const state of ["ok", "critical", "warning", "unknown", "undecided"] as const) expect(thingOf(kind, state, theme), `${kind} ${state} ${theme}`).not.toBe("");
  }
  for (const kind of ["supabase.data_api", "supabase.database"]) expect(thingOf(kind, "exposed", "light")).toContain("exposed");
  expect(thingOf("vercel.new-thing", "critical", "light")).toContain("other-critical-light");
});

test("the words of the screen stand on the map", () => {
  render(picture(scene("normal")));
  expect(screen.getByRole("heading", { name: "words" }).closest(".town")).not.toBeNull();
});

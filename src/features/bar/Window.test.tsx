import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Answer, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Preview } from "../../preview/Preview.tsx";
import { homeOf, stepOf, TESTED } from "../../test/home.ts";
import { answer } from "../../test/rust.ts";
import { SpeechContext, speechFor } from "../../i18n/texts.ts";
import { Window } from "./Window.tsx";

const at = (demo: string, step: number, mode: HomeSnapshot["mode"] = "live"): HomeSnapshot => ({ ...homeOf(stepOf(demo, step - 1)), mode });
const TEXT = { previewId: "p", text: "the text for an AI", masked: [{ kind: "email" as const, count: 2 }] };
const quiet = { ai_preview: () => TEXT, link_open: () => null, off_gap_seen: () => null };

function show(snapshot: HomeSnapshot) {
  const onConnect = vi.fn();
  const onSettings = vi.fn();
  const ui = (shown: HomeSnapshot) => <SpeechContext value={speechFor("en")}><Window serviceId="own" snapshot={shown} name="my-shop" life={null} onConnect={onConnect} onSettings={onSettings} /></SpeechContext>;
  const { rerender, container } = render(ui(snapshot));
  return { user: userEvent.setup(), onConnect, onSettings, container, next: (shown: HomeSnapshot) => rerender(ui(shown)) };
}
const title = (): string => screen.getByRole("heading", { level: 1 }).textContent ?? "";
/** In the bar itself. The same button may also wait behind "More". */
const press = (name: string | RegExp): HTMLElement => screen.getAllByRole("button", { name })[0]!;
const saying = (snapshot: HomeSnapshot, answers: (Answer | null)[]): HomeSnapshot => ({
  ...snapshot,
  findings: snapshot.findings.map((one) => (one.question?.mode === "each" ? { ...one, question: { ...one.question, subjects: one.question.subjects.map((subject, i) => ({ ...subject, answer: answers[i] ?? null, answeredAt: answers[i] ? `2026-12-15T06:0${i}:00Z` : null })) } } : one)),
});

afterEach(() => history.replaceState(null, "", "/"));

describe("every scene", () => {
  test("has at most one filled button, and it does something", async () => {
    answer(quiet);
    for (const { id, steps } of TESTED) for (const mode of ["live", "demo"] as const) for (const [i] of steps.entries()) {
      const { container, onConnect } = show(at(id, i + 1, mode));
      const filled = container.querySelectorAll<HTMLElement>("[data-look='fill']");
      const before = title();
      const isAsking = container.querySelector("fieldset") !== null;
      expect([id, i, filled.length]).toEqual([id, i, isAsking && mode === "live" ? 0 : 1]);
      await act(async () => filled[0]?.click());
      expect([id, i, title() !== before || onConnect.mock.calls.length === 1 || isAsking]).toEqual([id, i, true]);
      cleanup();
    }
  }, 30_000);
});

describe("a trouble", () => {
  test("has the same number, period and value before it on the map and in the table", async () => {
    answer(quiet);
    const { user, container } = show(at("deploy-regression", 4));
    const row = container.querySelector(".nw-rows")!.textContent!;
    expect(row).toMatch(/over 10 minutes24% · 30 of 124 requests · Before the deploy .* 0%/);
    await user.click(press("View as table"));
    expect(screen.getByRole("table").textContent).toMatch(/24% \(over 10 minutes\) · 30 of 124 requestsBefore the deploy .* 0%/);
  });

  test("the text for an AI is shown first, and what is shown is copied", async () => {
    const asked = answer(quiet);
    const { user } = show(at("deploy-regression", 4));
    await user.click(press("Copy for AI"));
    expect(await screen.findByText("the text for an AI")).toBeTruthy();
    expect(screen.getByText("Email addresses")).toBeTruthy();
    await user.click(press("Copy"));
    expect(await navigator.clipboard.readText()).toBe("the text for an AI");
    expect(await screen.findByText("Copied")).toBeTruthy();
    expect(asked.filter((one) => one.name === "ai_preview")).toHaveLength(1);
    await user.click(press("Back to the map"));
    await user.click(press("Copy for AI"));
    expect(screen.queryByText("Copied")).toBeNull();
  });

  test("the text stays when its problem ends while it is read, and can only be copied once it is there", async () => {
    answer(quiet);
    const { user, next } = show(at("deploy-regression", 4));
    await user.click(press("Copy for AI"));
    await screen.findByText("the text for an AI");
    next(at("deploy-regression", 1));
    await user.click(press("Copy"));
    expect(await screen.findByText("Copied")).toBeTruthy();
    cleanup();
    answer({ ...quiet, ai_preview: () => new Promise<never>(() => undefined) });
    const waiting = show(at("deploy-regression", 4));
    await waiting.user.click(press("Copy for AI"));
    expect(press("Copy").getAttribute("aria-disabled")).toBe("true");
  });

  test("that arrives is read out, and a pressed button that goes with it leaves the focus at the title", async () => {
    answer(quiet);
    const { next, container } = show(at("deploy-regression", 1));
    act(() => container.querySelector<HTMLElement>("[data-look='fill']")!.focus());
    next(at("deploy-regression", 4));
    await vi.waitFor(() => expect(screen.getAllByText(/^More errors|errors/i).length).toBeGreaterThan(1));
    expect(container.contains(document.activeElement)).toBe(true);
  });

  test("without a clipboard the text is marked, so that it can be copied by hand", async () => {
    answer(quiet);
    const { user } = show(at("deploy-regression", 4));
    await user.click(press("Copy for AI"));
    await screen.findByText("the text for an AI");
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("no"));
    await user.click(press("Copy"));
    expect(await screen.findByText(/Couldn't copy/)).toBeTruthy();
    expect(getSelection()?.toString()).toBe("the text for an AI");
  });

  test("a text that could not be made says why and can be asked for again", async () => {
    let tries = 0;
    answer({ ...quiet, ai_preview: () => { tries += 1; if (tries === 1) throw new Error("no"); return TEXT; } });
    const { user } = show(at("deploy-regression", 4));
    await user.click(press("Copy for AI"));
    expect(await screen.findByRole("alert")).toBeTruthy();
    await user.click(press("Try again"));
    expect(await screen.findByText("the text for an AI")).toBeTruthy();
  });

  test("the day says beside its deployment that nobody knows whether it was the cause", async () => {
    answer(quiet);
    const { user } = show(at("deploy-regression", 4));
    await user.click(press("What happened today"));
    expect(screen.getAllByText(/We don't know yet if this is the cause/)).toHaveLength(1);
  });
});

describe("without a problem", () => {
  test("what can't be read is told once, with what still works", () => {
    answer(quiet);
    const { container } = show(at("lost-connection", 2));
    const text = container.querySelector("main")!.textContent!;
    expect(text.match(/No answer/g)).toHaveLength(1);
    expect(text).toMatch(/Still.*Functions/);
    expect(text).toMatch(/whether those places are broken/);
  });

  test("a calm day says how many places were checked", () => {
    answer(quiet);
    const { container } = show(at("normal", 3));
    expect(container.querySelector("main")!.textContent).toMatch(/\d+ places.*Deployment/);
  });
});

describe("a question", () => {
  const open = at("open-table", 2);

  test("names both tables, and is answered one by one", async () => {
    const asked = answer({ ...quiet, intent_answer: () => open.findings[0]! });
    const { user, next } = show(open);
    expect(title()).toBe("Anyone can change the table coupons");
    expect(screen.getByText("order_memos")).toBeTruthy();
    await user.click(press("No"));
    next(saying(open, ["not_intended"]));
    expect(title()).toBe("Anyone can change the table order_memos");
    expect(within(screen.getByText("coupons").parentElement!).getByText("No")).toBeTruthy();
    await user.click(press("Undo"));
    const sent = asked.filter((one) => one.name === "intent_answer").map((one) => one.args as { subjectKeys: string[]; answer: Answer | null });
    const keys = open.findings[0]!.question!.subjects.map((one) => one.key);
    expect(sent).toEqual([expect.objectContaining({ subjectKeys: [keys[0]], answer: "not_intended" }), expect.objectContaining({ subjectKeys: [keys[0]], answer: null })]);
  });

  test("stays when all is answered, keeps the focus, and leaves by its filled button. The answer can still be changed", async () => {
    answer({ ...quiet, intent_answer: () => open.findings[0]! });
    const half = saying(open, ["unsure"]);
    const { user, next, container } = show(half);
    await user.click(press("I'm not sure"));
    next(saying(open, ["unsure", "unsure"]));
    expect(title()).toBe("Everything is answered");
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
    await user.click(container.querySelector("[data-look='fill']")!);
    expect(title()).toMatch(/^2 tables/i);
    await user.click(press("Change the answer"));
    expect(title()).toBe("Everything is answered");
  });

  test("leads to the text for an AI, the official page, today and the table, and back", async () => {
    const asked = answer(quiet);
    const { user } = show(open);
    await user.click(press("Official docs"));
    expect(asked.some((one) => one.name === "link_open")).toBe(true);
    for (const name of ["Copy for AI", "What happened today", "View as table"]) {
      await user.click(press(name));
      expect(title()).not.toMatch(/coupons/);
      await user.click(press("Back to the question"));
      expect(title()).toMatch(/coupons/);
    }
  });

  test("says why an answer was refused", async () => {
    answer({ ...quiet, intent_answer: () => { throw new Error("no"); } });
    const { user } = show(open);
    await user.click(press("No"));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(title()).toMatch(/coupons/);
    await user.click(press("View as table"));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("is not on the way when it was withdrawn", async () => {
    answer({ ...quiet, intent_answer: () => open.findings[0]! });
    const { user, next } = show(open);
    await user.click(press("No"));
    next(at("open-table", 1));
    expect(title()).toBe("Things look fine right now");
    expect(press("What happened today").dataset["look"]).toBe("fill");
  });

  test("Undo that is gone leaves the focus inside, so that Esc still works", async () => {
    answer({ ...quiet, intent_answer: () => open.findings[0]! });
    const { user, next } = show(saying(open, ["unsure"]));
    await user.click(press("Undo"));
    next(open);
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });
});

describe("the pages", () => {
  test("what happened on an earlier day stands under its date, not under today", async () => {
    answer(quiet);
    const base = at("normal", 3);
    const old = { ...base.timeline[0]!, id: "old", at: "2026-12-10T06:00:00Z" };
    const { user } = show({ ...base, timeline: [old] });
    await user.click(press("What happened today"));
    expect(screen.getByText("Nothing yet")).toBeTruthy();
    expect(screen.getByRole("heading", { level: 2, name: "December 10" }).nextElementSibling?.textContent).toMatch(/:00/);
  });

  test("Esc closes the menu first and then goes back one step", async () => {
    answer(quiet);
    const { user, container } = show(at("normal", 1));
    await user.click(press("How to read this"));
    const more = container.querySelector("details")!;
    act(() => { more.open = true; });
    await user.keyboard("{Escape}");
    expect([more.open, title()]).toEqual([false, "How to read this"]);
    await user.keyboard("{Escape}");
    expect(title()).toBe("Things look fine right now");
  });

  test("the time while the app was off counts as read when its page is left", async () => {
    const asked = answer(quiet);
    const base = at("lost-connection", 2);
    const offGap = { from: "2026-12-15T01:00:00Z", to: "2026-12-15T04:00:00Z", backfill: "done" as const, findings: [], unseen: [] };
    const { user, container } = show({ ...base, monitor: { ...base.monitor, offGap } });
    await user.click(container.querySelector("[data-look='fill']")!);
    expect(title()).toBe("Monitoring status");
    expect(screen.getAllByText("No answer").length).toBeGreaterThan(0);
    expect(asked.some((one) => one.name === "off_gap_seen")).toBe(false);
    await user.click(press("Back to the map"));
    await vi.waitFor(() => expect(asked.filter((one) => one.name === "off_gap_seen")).toHaveLength(1));
  });

  test("the settings and the own service are the window's to open", async () => {
    answer(quiet);
    const { user, onConnect, onSettings } = show(at("normal", 1, "demo"));
    await user.click(press("Connect my service"));
    await user.click(press("Settings"));
    expect([onConnect.mock.calls.length, onSettings.mock.calls.length]).toEqual([1, 1]);
  });

  test("no page of any scene shows a key instead of a text", async () => {
    for (const connect of ["new-demo", "new-people"]) for (const [demo, step] of [["deploy-regression", 4], ["open-table", 3], ["traffic-surge", 3], ["lost-connection", 4]] as const) {
      history.replaceState(null, "", `/?connect=${connect}&demo=${demo}&step=${step}&bar=off`);
      const { container } = render(<Preview />);
      for (const deed of ["today", "table", "guide"]) {
        await act(async () => container.querySelector<HTMLElement>(`[data-focus='${deed}']`)!.click());
        expect(container.textContent).not.toMatch(/\b(ui|page|guide|life|bar|mask|today|flow|home|node_hint|undefined)\.?[a-z_]*\.[a-z_]+\b|undefined/);
      }
      cleanup();
    }
  });

  test("in the preview an answer comes back with the next picture", async () => {
    history.replaceState(null, "", "/?connect=new-own&demo=open-table&step=2&bar=off&locale=en");
    const user = userEvent.setup();
    render(<Preview />);
    await user.click(press("No"));
    expect(title()).toBe("Anyone can change the table order_memos");
    await user.click(press("Undo"));
    expect(title()).toBe("Anyone can change the table coupons");
  });
});

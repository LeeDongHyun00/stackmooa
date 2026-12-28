import { describe, expect, test } from "vitest";
import { deckOf, type Offer } from "./deck.ts";
import { back, look, MAP, type State, type Where } from "./where.ts";

const QUESTION: Where = { view: "question", about: { id: "q", startedAt: "" }, from: MAP };
const offer = (part: Partial<Offer> = {}): Offer => ({ where: MAP, state: "calm", isDemo: false, hasDocs: false, question: null, asking: null, ...part });
const fillOf = (part: Partial<Offer>) => deckOf(offer(part)).fill?.deed ?? null;
const deedsOf = (part: Partial<Offer>) => deckOf(offer(part)).items.map((one) => one.deed);

describe("the filled button", () => {
  test.each<[State, string | null]>([["calm", "today"], ["trouble", "ai"], ["unread", "watching"], ["question", null]])("on an own service that is %s it leads to %s", (state, deed) => {
    expect(fillOf({ state, question: state === "question" ? { left: 2, answered: 0 } : null })).toBe(deed);
  });

  test("while the demo runs it is the own service in every state, and what else comes next stands beside it", () => {
    for (const state of ["calm", "trouble", "unread"] as const) expect(fillOf({ state, isDemo: true })).toBe("connect");
    expect(deedsOf({ state: "trouble", isDemo: true })[0]).toBe("ai");
    const asked = deckOf(offer({ state: "question", isDemo: true, question: { left: 1, answered: 0 } }));
    expect([asked.hasAnswers, asked.fill, asked.tail[0]?.deed]).toEqual([true, null, "connect"]);
  });

  test("the text for an AI is copied, in the demo too", () => {
    const where = look(MAP, "ai", QUESTION.about);
    expect([fillOf({ where }), fillOf({ where, isDemo: true })]).toEqual(["copy", "copy"]);
  });

  test("nothing is offered twice", () => {
    for (const state of ["calm", "trouble", "unread", "question"] as const) for (const where of [MAP, QUESTION, look(MAP, "today"), look(QUESTION, "ai", QUESTION.about)]) for (const isDemo of [true, false]) for (const question of [null, { left: 1, answered: 1 }, { left: 0, answered: 2 }]) {
      const { fill, items, tail } = deckOf(offer({ where, state, isDemo, question, hasDocs: true, asking: "open" }));
      const deeds = [...(fill ? [fill] : []), ...items, ...tail].map((one) => one.deed);
      expect(deeds).toEqual([...new Set(deeds)]);
    }
  });
});

describe("a question", () => {
  test("leads to the text for an AI, the official page, today and the table", () => {
    const deeds = deedsOf({ state: "question", question: { left: 2, answered: 0 }, hasDocs: true });
    expect(deeds).toEqual(["ai", "docs", "today", "table", "guide"]);
  });

  test("can be taken back as soon as something was answered, and leads to the map when all is said", () => {
    expect(deedsOf({ state: "question", where: QUESTION, question: { left: 1, answered: 1 } })[0]).toBe("undo");
    expect(fillOf({ where: QUESTION, question: { left: 0, answered: 2 } })).toBe("back");
  });

  test("beside another trouble it has a way back to the map, and the map has a way to it", () => {
    expect(deedsOf({ state: "trouble", where: QUESTION, question: { left: 1, answered: 0 } })).toContain("back");
    expect(deckOf(offer({ state: "trouble", asking: "open" })).items[0]).toMatchObject({ deed: "question", text: "bar.question" });
    expect(deckOf(offer({ state: "trouble", asking: "answered" })).items[0]).toMatchObject({ deed: "question", text: "bar.answers" });
  });
});

describe("the way back", () => {
  test("looking something up in the middle of a question comes back to the question", () => {
    const table = look(look(QUESTION, "today"), "table");
    expect(back(table)).toBe(QUESTION);
    expect(deckOf(offer({ where: table })).fill?.text).toBe("bar.to_question");
    expect(back(QUESTION)).toBe(MAP);
  });

  test("the button of the open page goes back, and the map asks where the headline asks", () => {
    expect(look(look(MAP, "today"), "today")).toBe(MAP);
    expect(deckOf(offer({ where: look(MAP, "table") })).fill?.text).toBe("bar.to_map");
    expect(deckOf(offer({ where: look(MAP, "table"), state: "question" })).fill?.text).toBe("bar.to_question");
  });
});

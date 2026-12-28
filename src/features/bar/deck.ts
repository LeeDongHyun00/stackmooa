// Which buttons the bar offers. At most one is filled, and what it promises it does. Knows nothing about looks.

import type { TextKey } from "../../i18n/texts.ts";
import type { State, Where } from "./where.ts";

export type Deed = "today" | "table" | "guide" | "watching" | "ai" | "copy" | "docs" | "back" | "question" | "connect" | "undo" | "settings";

/** always: never leaves the bar. slim: waits behind "More" in a narrow window. rare: already in a middling one. more: always waits there. */
export type Room = "always" | "slim" | "rare" | "more";

export interface Item { deed: Deed; text: TextKey; room: Room }

export interface Deck {
  /** The three answers stand first, all alike. */
  hasAnswers: boolean;
  fill: Item | null;
  items: Item[];
  /** At the other end */
  tail: Item[];
}

export interface Offer {
  where: Where;
  state: State;
  isDemo: boolean;
  /** An official page belongs to what is on the screen. */
  hasDocs: boolean;
  /** The question on the screen: how many wait for an answer, how many have one */
  question: { left: number; answered: number } | null;
  /** Something else than the headline asks, or the problem of the headline was asked about and answered. */
  asking: "open" | "answered" | null;
}

const item = (deed: Deed, text: TextKey, room: Room = "always"): Item => ({ deed, text, room });
const CONNECT = item("connect", "action.connect");
const COPY = item("ai", "bar.copy_ai");
const LOOKS = [item("today", "ui.timeline", "slim"), item("table", "ui.view_table", "slim"), item("guide", "ui.legend", "rare")];

/** On the own service every state has one thing that comes next. */
const NEXT: Record<Exclude<State, "question">, Item> = { calm: item("today", "ui.timeline"), trouble: COPY, unread: item("watching", "bar.unread") };

const backOf = ({ from }: Where, state: State): Item =>
  item("back", from?.view === "question" || (from?.view === "map" && state === "question") ? "bar.to_question" : "bar.to_map");

function besideQuestion({ where, state, hasDocs }: Offer, answered: number): Item[] {
  return [
    ...(answered > 0 ? [item("undo", "action.undo")] : []),
    ...(where.view === "question" && state !== "question" ? [backOf(where, state)] : []),
    item("ai", "bar.copy_ai", "slim"),
    ...(hasDocs ? [item("docs", "bar.docs", "rare")] : []),
    ...LOOKS.map((one) => ({ ...one, room: "more" as const })),
  ];
}

/** The filled button of the own service, and what stands beside it in any case */
function plan(offer: Offer): { next: Item | null; items: Item[] } {
  const { where, state, hasDocs, question, asking } = offer;
  const docs = hasDocs ? [item("docs", "bar.docs", "rare")] : [];
  if (question) {
    if (question.left > 0) return { next: null, items: besideQuestion(offer, question.answered) };
    return { next: backOf({ ...where, from: null }, "calm"), items: [item("undo", "action.undo"), item("ai", "bar.copy_ai", "slim"), ...docs, ...LOOKS] };
  }
  if (where.view === "ai") return { next: item("copy", "bar.copy"), items: [backOf(where, state), ...LOOKS] };
  if (where.view !== "map") return { next: backOf(where, state), items: LOOKS };
  if (state === "question") return { next: null, items: LOOKS };
  const ask = asking ? [item("question", asking === "open" ? "bar.question" : "bar.answers")] : [];
  return { next: NEXT[state], items: [...ask, ...docs, ...LOOKS.filter((one) => one.deed !== NEXT[state].deed)] };
}

export function deckOf(offer: Offer): Deck {
  const { next, items } = plan(offer);
  const { isDemo, where } = offer;
  const settings = item("settings", "action.settings");
  const hasAnswers = (offer.question?.left ?? 0) > 0;
  // While the demo runs, the own service is the one thing to go on to. Only the text for an AI is finished first.
  if (isDemo && where.view !== "ai") {
    return hasAnswers ? { hasAnswers, fill: null, items, tail: [CONNECT, settings] } : { hasAnswers, fill: CONNECT, items: next ? [next, ...items] : items, tail: [settings] };
  }
  return { hasAnswers, fill: next, items, tail: [...(isDemo ? [CONNECT] : []), settings] };
}

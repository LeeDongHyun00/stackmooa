// Which page one is on, and which one "back" leads to. Knows nothing about looks.

import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { keyOf, sortFindings } from "../lead/findings.ts";

export type Look = "today" | "table" | "guide" | "watching" | "ai";

/** One problem. The same one that ends and comes back has another beginning. */
export type Subject = Pick<Finding, "id" | "startedAt">;

export interface Where {
  view: "map" | "question" | Look;
  /** What the question or the text for an AI is about. It stays with its problem when another one takes the first place, or when it was answered. */
  about: Subject | null;
  /** Null on the map */
  from: Where | null;
}

export const MAP: Where = { view: "map", about: null, from: null };

const isLook = ({ view }: Where): boolean => view !== "map" && view !== "question";

/** Where "back" leads. Whoever looks something up in the middle of a question comes back to the question. */
export const back = ({ from }: Where): Where => from ?? MAP;

/** Pressing the button of the open page again goes back. Pages take the place of each other, so back is always one step. */
export function look(where: Where, view: Look, about: Subject | null = null): Where {
  return where.view === view ? back(where) : { view, about, from: isLook(where) ? where.from : where };
}

export const askAbout = ({ id, startedAt }: Subject): Where => ({ view: "question", about: { id, startedAt }, from: MAP });

/** The answer of the screen in one word: it decides what the bar offers. */
export type State = "calm" | "trouble" | "unread" | "question";

const isAsked = ({ question, status }: Finding): boolean => status === "open" && question !== null && question.subjects.some((one) => one.answer === null);

export interface Standing {
  state: State;
  /** The problem that the headline is about */
  lead: Finding | null;
  /** What still waits for an answer */
  asked: Finding | null;
  /** What the bar leads to: another question, or the answered one of the headline, so that the answer can be changed */
  asking: { finding: Finding; is: "open" | "answered" } | null;
}

export function standingOf(snapshot: HomeSnapshot, isBlind: boolean): Standing {
  const { lead, open } = sortFindings(snapshot);
  const asked = open.find(isAsked) ?? null;
  const asking = asked ? (asked === lead ? null : { finding: asked, is: "open" as const }) : lead?.question ? { finding: lead, is: "answered" as const } : null;
  if (lead) return { state: lead === asked ? "question" : "trouble", lead, asked, asking };
  return { state: snapshot.headline.tone === "unknown" && isBlind ? "unread" : "calm", lead, asked, asking };
}

const questionIn = ({ findings }: HomeSnapshot, { view, about }: Where): Finding | null =>
  (view === "question" && about && findings.find((one) => keyOf(one) === keyOf(about) && one.question !== null)) || null;

/** A question that was withdrawn is no place to be any more, nor to go back to. */
export function settled(snapshot: HomeSnapshot, where: Where): Where {
  if (where.view === "question") return questionIn(snapshot, where) ? where : MAP;
  return where.from?.view === "question" && !questionIn(snapshot, where.from) ? { ...where, from: MAP } : where;
}

/** The question on the screen. When the headline asks, the map asks at once. An answered one stays until one goes back. */
export const questionOn = (snapshot: HomeSnapshot, { state, asked }: Standing, where: Where): Finding | null =>
  where.view === "map" ? (state === "question" ? asked : null) : questionIn(snapshot, where);

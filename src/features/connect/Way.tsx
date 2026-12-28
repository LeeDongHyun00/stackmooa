import { createContext, use } from "react";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";

export type PartState = "done" | "now" | "next" | "skipped";

/** What a person has to do as they would count it: one account after the other, then the project. Not our pages. */
export interface Part {
  name: string;
  state: PartState;
}

export interface WayThere {
  parts: readonly Part[];
  /** How many thirds of the part that is on are behind them: the token was made, and it was pasted */
  thirds: 0 | 1 | 2;
}

export const WayContext = createContext<WayThere>({ parts: [], thirds: 0 });

const WORDS: Record<PartState, TextKey> = { done: "connect.way.done", now: "connect.way.now", next: "connect.way.next", skipped: "connect.way.skipped" };

/** How far they are. It stands in the same place on every page of connecting. */
export function Way() {
  const { t } = useSpeech();
  const { parts, thirds } = use(WayContext);
  if (!parts.length) return null;
  return (
    <ol className="way" aria-label={t("connect.way")}>
      {parts.map(({ name, state }) => (
        <li key={name} data-state={state} data-thirds={state === "now" ? thirds : undefined} aria-current={state === "now" ? "step" : undefined}>
          <span className="way-name">{state === "done" && <span aria-hidden="true">✓ </span>}{name}</span>
          <span className={state === "skipped" ? "way-skipped" : "way-word"}>{` ${t(WORDS[state])}`}</span>
          <i aria-hidden="true" />
        </li>
      ))}
    </ol>
  );
}

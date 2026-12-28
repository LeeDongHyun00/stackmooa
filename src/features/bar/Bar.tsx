import { type ReactNode, useRef } from "react";
import { ANSWERS, type Answer, type Finding } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { Icon } from "../sheet/Icon.tsx";
import { wordOfAnswer } from "../words/question.ts";
import type { Deck, Deed, Item, Room } from "./deck.ts";
import type { Where } from "./where.ts";

interface BarProps {
  deck: Deck;
  view: Where["view"];
  /** The question that the three answers belong to */
  asked: Finding | null;
  isBusy: boolean;
  /** There is nothing to copy yet. */
  isWriting: boolean;
  onDo: (deed: Deed) => void;
  onAnswer: (answer: Answer) => void;
  /** What was just done, or why it was refused */
  children?: ReactNode;
}

const LOOKS: ReadonlySet<Deed> = new Set(["today", "table", "guide"]);
const WAITING: ReadonlySet<Room> = new Set(["slim", "rare", "more"]);

/** The one row for pressing. It never moves, and the filled button stands first. */
export function Bar({ deck: { hasAnswers, fill, items, tail }, view, asked, isBusy, isWriting, onDo, onAnswer, children }: BarProps) {
  const { t } = useSpeech();
  const more = useRef<HTMLDetailsElement>(null);
  const run = (deed: Deed): void => {
    if (more.current?.open) {
      more.current.open = false;
      more.current.querySelector("summary")?.focus();
    }
    onDo(deed);
  };
  const button = ({ deed, text, room }: Item, look: "fill" | "plain" = "plain") => (
    <button key={deed} type="button" className="nw-button" data-focus={deed} data-look={look} data-bare={LOOKS.has(deed) || deed === "undo" || deed === "settings"} data-room={room} aria-pressed={LOOKS.has(deed) ? view === deed : undefined} aria-disabled={(deed === "undo" && isBusy) || (deed === "copy" && isWriting) ? true : undefined} onClick={() => run(deed)}>
      {t(text)}{deed === "docs" && <Icon name="out" />}
    </button>
  );
  const waiting = items.filter((one) => WAITING.has(one.room));
  return (
    <footer className="nw-bar" aria-label={t("bar.name")}>
      <div className="nw-told" aria-live="polite">{children}</div>
      {hasAnswers && asked && (
        <fieldset aria-label={t("question.if_answered")}>
          {ANSWERS.map((one) => <button key={one} type="button" className="nw-button" data-look="even" aria-disabled={isBusy} onClick={() => onAnswer(one)}>{t(wordOfAnswer(asked, one))}</button>)}
        </fieldset>
      )}
      {fill && button({ ...fill, room: "always" }, "fill")}
      {items.filter((one) => one.room !== "more").map((one) => button(one))}
      {waiting.length > 0 && (
        <details ref={more} className="nw-more" data-room={waiting.some((one) => one.room === "more") ? "more" : waiting.some((one) => one.room === "rare") ? "rare" : "slim"}>
          <summary className="nw-button" data-bare="true">{t("home.more")}</summary>
          <div>{waiting.map((one) => button(one))}</div>
        </details>
      )}
      <span className="nw-gap" />
      {tail.map((one) => button(one, one.deed === "connect" && hasAnswers ? "fill" : "plain"))}
    </footer>
  );
}

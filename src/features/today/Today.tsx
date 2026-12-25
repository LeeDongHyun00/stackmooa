import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import type { HomeSnapshot, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { useSize } from "../../hooks/useSize.ts";
import { whenFontsCome } from "../../hooks/whenFontsCome.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import { Icon } from "../sheet/Icon.tsx";
import { StateMark } from "../state/StateMark.tsx";
import { fitting, leavingOrder } from "./fitToday.ts";
import "./today.css";

/** Most that are drawn to be measured. A line never holds more, and a day may have hundreds. */
const MOST_DRAWN = 10;
const FIRST = { width: 1200, height: 56 };

/** The line of today: what fits stands in it, the rest is counted. */
function useFitting(line: RefObject<HTMLElement | null>, drawn: TimelineEntry[], leftOut: number, ...changes: unknown[]): Set<string> {
  const [shown, setShown] = useState<Set<string>>(() => new Set(drawn.map((one) => one.id)));
  useLayoutEffect(() => {
    const element = line.current;
    if (!element) return undefined;
    const fit = (): void => {
      const width = (selector: string): number => element.querySelector<HTMLElement>(selector)?.offsetWidth ?? 0;
      const events = element.querySelector<HTMLElement>(".events");
      if (!events) return;
      // The words of the switch give way before the newest event is cut. Loosened first: a shortened event would be measured too short.
      element.setAttribute("data-tight", "false");
      const widths = new Map([...element.querySelectorAll<HTMLElement>("[data-event]")].map((one) => [one.dataset["event"], one.offsetWidth]));
      const widthOf = (id: string): number => widths.get(id) ?? 0;
      const fitted = (): Set<string> => fitting(drawn, widthOf, events.clientWidth, width(".rest"), leftOut);
      const isShort = (stay: Set<string>): boolean => [...stay].reduce((sum, id) => sum + widthOf(id), width(".rest")) > events.clientWidth;
      let stay = fitted();
      if (stay.size <= 1 && isShort(stay)) {
        element.setAttribute("data-tight", "true");
        stay = fitted();
      }
      setShown((before) => (before.size === stay.size && [...stay].every((id) => before.has(id)) ? before : stay));
    };
    fit();
    return whenFontsCome(fit);
    // oxlint-disable-next-line react/exhaustive-deps
  }, changes);
  return shown;
}

export interface TodayProps {
  snapshot: HomeSnapshot;
  onEvent: (event: TimelineEntry) => void;
  onAll: () => void;
  isGuide: boolean;
  onGuide: () => void;
  isTable: boolean;
  onTable: () => void;
  /** Null where the system or the settings already keep everything still */
  isStopped: boolean | null;
  onStop: () => void;
}

const wordsOf = (event: TimelineEntry, { say, show, t, nameOf }: Speech): string =>
  `${t(`severity.${event.severity}`)}. ${show({ type: "time", value: event.at })}. ${say(event.message)}. ${nameOf(event.target)}`;

/** Today in one line, the newest first (H-5), and the switches of the map */
export function Today({ snapshot, onEvent, onAll, isGuide, onGuide, isTable, onTable, isStopped, onStop }: TodayProps) {
  const speech = useSpeech();
  const { t, say, show } = speech;
  const line = useRef<HTMLElement>(null);
  const size = useSize(line, FIRST);
  const { timeline } = snapshot;
  const strongest = new Set(leavingOrder(timeline).slice(-MOST_DRAWN));
  const drawn = timeline.filter((one) => strongest.has(one.id));
  const shown = useFitting(line, drawn, timeline.length - drawn.length, speech, snapshot, size, isStopped);
  const left = timeline.length - drawn.filter((one) => shown.has(one.id)).length;
  const motion = isStopped ? t("home.play_arrows") : t("home.stop_arrows");
  return (
    <footer className="strip" ref={line} aria-label={t("ui.timeline")}>
      <h2>{t("ui.timeline")}</h2>
      <div className="events">
        {timeline.length === 0 && <p className="nothing">{t("ui.no_events")}</p>}
        {drawn.map((one) => (
          <button key={one.id} type="button" className="event" data-event={one.id} data-focus={`event ${one.id}`} data-hidden={!shown.has(one.id)} title={wordsOf(one, speech)} aria-label={wordsOf(one, speech)} onClick={() => onEvent(one)}>
            <StateMark mark={one.severity} tone={one.severity} size={16} /><time dateTime={one.at}>{show({ type: "time", value: one.at })}</time><span>{say(one.message)}</span>
          </button>
        ))}
        {timeline.length > 1 && <button type="button" className="home-quiet rest" data-focus="earlier" data-hidden={left === 0} onClick={onAll}>{t("home.earlier", { count: { type: "count", value: Math.max(1, left) } })}</button>}
      </div>
      {isStopped !== null && <button type="button" className="home-quiet motion" data-focus="motion" aria-label={motion} title={motion} onClick={onStop}><Icon name={isStopped ? "play" : "pause"} /><span>{motion}</span></button>}
      <button type="button" className="home-quiet" data-focus="guide" aria-expanded={isGuide} onClick={onGuide}>{t("ui.legend")}</button>
      <button type="button" className="home-quiet" data-focus="table" aria-pressed={isTable} onClick={onTable}>{t("ui.view_table")}</button>
    </footer>
  );
}

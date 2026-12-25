import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useSpeech } from "../../i18n/texts.ts";
import { Icon } from "./Icon.tsx";
import "./sheet.css";

/** Only while something follows below the edge, the last line fades. */
function useFollows(box: { current: HTMLElement | null }): boolean {
  const [isMore, setIsMore] = useState(false);
  useEffect(() => {
    const element = box.current;
    if (!element) return undefined;
    const look = (): void => setIsMore(element.scrollHeight - element.clientHeight - element.scrollTop > 1);
    look();
    const watch = new ResizeObserver(look);
    [element, ...element.children].forEach((one) => watch.observe(one));
    element.addEventListener("scroll", look, { passive: true });
    return () => { watch.disconnect(); element.removeEventListener("scroll", look); };
  }, [box]);
  return isMore;
}

interface SheetProps { title: string; onClose: () => void; children: ReactNode }

/** What is opened stands beside the map, not over it. It takes the focus once, so that it is read out. */
export function Sheet({ title, onClose, children }: SheetProps) {
  const { t } = useSpeech();
  const heading = useRef<HTMLHeadingElement>(null);
  const box = useRef<HTMLElement>(null);
  const isMore = useFollows(box);
  useLayoutEffect(() => {
    heading.current?.focus({ preventScroll: true });
    // In a very small window it stands below the map, where nobody would see that it has opened.
    const [sheet, frame] = [heading.current?.closest(".sheet"), heading.current?.closest(".home-frame")];
    if (sheet && frame && sheet.getBoundingClientRect().bottom > frame.getBoundingClientRect().bottom + 1) sheet.scrollIntoView({ block: "start" });
  }, []);
  return (
    <aside className="sheet" aria-labelledby="sheet-title" data-more={isMore}>
      {/* It scrolls, so the keyboard must be able to reach it. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <section className="sheet-scroll" ref={box} tabIndex={isMore ? 0 : -1} aria-labelledby="sheet-title">
        <div className="sheet-body"><h2 id="sheet-title" ref={heading} tabIndex={-1}>{title}</h2>{children}</div>
      </section>
      <button type="button" className="sheet-close" aria-label={t("action.close")} title={t("action.close")} onClick={onClose}><Icon name="close" /></button>
    </aside>
  );
}

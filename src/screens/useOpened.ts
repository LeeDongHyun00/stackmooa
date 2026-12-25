import { type RefObject, useCallback, useLayoutEffect, useRef, useState } from "react";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { isSame, type Opened } from "../features/sheet/opened.ts";

/** False as soon as the thing is no longer part of the service. */
function isThere({ nodes, edges, groups }: HomeSnapshot, one: Opened): boolean {
  if (!("id" in one)) return true;
  const isPlace = (id: string): boolean => nodes.some((node) => node.id === id && node.presence !== "absent");
  if (one.kind === "place") return isPlace(one.id);
  if (one.kind === "group") return groups.some((group) => group.id === one.id);
  return edges.some((edge) => edge.id === one.id && isPlace(edge.from) && isPlace(edge.to));
}

const focusOn = (root: HTMLElement, key: string | null): void => {
  const same = key === null ? undefined : [...root.querySelectorAll<HTMLElement | SVGElement>("[data-focus]")].find((one) => one.dataset["focus"] === key);
  (same ?? root.querySelector<HTMLElement>("main"))?.focus({ preventScroll: same === undefined });
};

/** With every new snapshot elements may go. The focus then moves to what took their place, or to the main part, never to nowhere. */
function useKeptFocus(root: RefObject<HTMLElement | null>): void {
  const last = useRef<Element | null>(null);
  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return undefined;
    const note = ({ target }: FocusEvent): void => { last.current = target as Element; };
    element.addEventListener("focusin", note);
    return () => element.removeEventListener("focusin", note);
  }, [root]);
  useLayoutEffect(() => {
    const before = last.current;
    if (!root.current || !before || before.isConnected) return;
    last.current = null;
    if (document.activeElement === document.body) focusOn(root.current, (before as HTMLElement).dataset?.["focus"] ?? null);
  });
}

export interface OpenedControl {
  opened: Opened | null;
  /** Opens it, or closes it when it is already open. */
  toggle: (target: Opened) => void;
  /** Opens it also when it is open. */
  open: (target: Opened) => void;
  close: () => void;
}

/** What stands open beside the map. Closing gives the focus back to what opened it. */
export function useOpened(root: RefObject<HTMLElement | null>, snapshot: HomeSnapshot): OpenedControl {
  const [opened, setOpened] = useState<Opened | null>(null);
  const opener = useRef<string | null>(null);
  const current = opened && isThere(snapshot, opened) ? opened : null;
  // Forgotten, so that it does not open by itself when it comes back.
  if (opened && !current) setOpened(null);
  useKeptFocus(root);
  const open = useCallback((target: Opened): void => {
    const from = document.activeElement;
    // Inside the sheet the first opener stays: it is still there when the sheet closes.
    if (!from?.closest(".sheet")) opener.current = from?.closest<HTMLElement>("[data-focus]")?.dataset["focus"] ?? null;
    setOpened(target);
  }, []);
  const close = useCallback((): void => {
    setOpened(null);
    const element = root.current;
    if (element) queueMicrotask(() => focusOn(element, opener.current));
  }, [root]);
  const toggle = useCallback((target: Opened): void => (isSame(current, target) ? close() : open(target)), [current, close, open]);
  return { opened: current, toggle, open, close };
}

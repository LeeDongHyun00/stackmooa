import { type FocusEvent, type RefObject, useLayoutEffect, useRef, useState } from "react";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import { keyOf } from "./findings.ts";

/** 사용자가 고른 카드. "auto"면 문장이 가리키는 카드가 펼쳐지고, null이면 모두 접혀 있다. */
type Chosen = string | null;
const AUTO = "auto";

export interface OpenCard {
  /** 펼친 카드의 키 */
  shown: string | null;
  open: (key: string) => void;
  collapse: () => void;
  /** 카드들을 감싼 요소에 붙인다. */
  frame: {
    ref: RefObject<HTMLDivElement | null>;
    onFocus: (event: FocusEvent) => void;
    onBlur: (event: FocusEvent) => void;
  };
}

const findingAt = (element: Element): string | null => element.closest<HTMLElement>("[data-finding]")?.dataset["finding"] ?? null;

/** 그 문제가 지금 놓인 자리. 펼친 카드, 접힌 카드의 단추, 접어 둔 일 가운데 하나다. */
function placeOf(root: HTMLElement, key: string | null): HTMLElement | null {
  const place = [...root.querySelectorAll<HTMLElement>("[data-finding]")].find((one) => one.dataset["finding"] === key);
  if (!place || place.tagName === "ARTICLE") return place ?? null;
  const shelf = place.closest("details");
  return (shelf && !shelf.open ? shelf.querySelector("summary") : place.querySelector("button")) ?? null;
}

/** 어느 카드가 펼쳐져 있는지와, 화면이 새로 그려져도 초점이 갈 곳을 정한다. held는 창을 띄워 쓰고 있는 카드다. */
export function useOpenCard(open: Finding[], lead: Finding | null, held: string | null): OpenCard {
  const leadKey = lead && keyOf(lead);
  const [chosen, setChosen] = useState<Chosen>(AUTO);
  /** 사용자가 고른 것이 아니라, 쓰고 있어서 붙잡아 둔 카드면 참 */
  const [isPinned, setIsPinned] = useState(false);
  const [seenLead, setSeenLead] = useState(leadKey);
  const [focused, setFocused] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  /** 다음에 그린 뒤 초점을 옮길 문제 */
  const next = useRef<string | null>(null);
  const last = useRef<{ element: Element; key: string | null } | null>(null);
  const isOpen = (key: string | null): boolean => open.some((one) => keyOf(one) === key);

  if (seenLead !== leadKey) {
    setSeenLead(leadKey);
    const inUse = held ?? focused;
    if (chosen === AUTO && inUse !== null && inUse === seenLead && isOpen(inUse)) {
      setChosen(inUse);
      setIsPinned(true);
    } else if (chosen === null || (isPinned && inUse !== chosen)) {
      // 모두 접어 둔 것과 다 쓴 카드는 더 급한 문제를 가리지 않는다.
      setChosen(AUTO);
      setIsPinned(false);
    }
  }
  // 사라진 문제는 잊는다. 그러지 않으면 돌아왔을 때 저절로 펼쳐진다.
  if (chosen !== AUTO && chosen !== null && !isOpen(chosen)) setChosen(AUTO);

  useLayoutEffect(() => {
    if (!root.current) return;
    if (next.current !== null) {
      placeOf(root.current, next.current)?.focus({ preventScroll: true });
      next.current = null;
    }
    // 초점이 있던 것이 사라졌으면 그 문제가 옮겨 간 자리로, 문제도 없으면 본문으로 보낸다.
    if (last.current === null || last.current.element.isConnected || document.activeElement !== document.body) return;
    const { key } = last.current;
    last.current = null;
    (placeOf(root.current, key) ?? root.current.closest("main"))?.focus({ preventScroll: true });
  });

  const shown = chosen === AUTO ? leadKey : chosen;
  const change = (to: Chosen, focus: string | null): void => {
    next.current = focus;
    setChosen(to);
    setIsPinned(false);
  };
  return {
    shown,
    open: (key) => change(key === leadKey ? AUTO : key, key),
    collapse: () => change(shown === leadKey ? null : AUTO, shown),
    frame: {
      ref: root,
      onFocus: ({ target }) => {
        const key = findingAt(target);
        last.current = { element: target, key };
        setFocused(key);
      },
      // 다른 프로그램으로 옮겨 가도 blur가 온다. 그때는 초점이 있던 자리가 그대로이므로 잊지 않는다.
      onBlur: ({ target }) => {
        if (document.activeElement === target) return;
        last.current = null;
        setFocused(null);
      },
    },
  };
}

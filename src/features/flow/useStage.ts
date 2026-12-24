import { type RefObject, useLayoutEffect, useState, useSyncExternalStore } from "react";

export interface Size { width: number; height: number }

/** 틀의 크기. 창이나 배율이 바뀌면 따라 바뀐다. 아직 재지 못했으면 0이다. */
export function useSize(frame: RefObject<HTMLElement | null>): Size {
  const [size, setSize] = useState<Size>({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return undefined;
    const measure = (): void => {
      // 그림자가 번질 여백(padding)은 그림의 자리가 아니다.
      const { paddingLeft, paddingRight, paddingBottom } = getComputedStyle(element);
      const width = Math.max(0, element.clientWidth - (parseFloat(paddingLeft) || 0) - (parseFloat(paddingRight) || 0));
      const height = Math.max(0, element.clientHeight - (parseFloat(paddingBottom) || 0));
      setSize((old) => (old.width === width && old.height === height ? old : { width, height }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [frame]);
  return size;
}

function watchRoot(onChange: () => void): () => void {
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-motion"] });
  return () => observer.disconnect();
}

const FORCED = "(forced-colors: active)";

function watchForced(onChange: () => void): () => void {
  const media = matchMedia(FORCED);
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
}

/** useLook이 문서에 적어 둔 밝기와 움직임, 그리고 고대비. 캔버스는 CSS를 따르지 않으므로 직접 읽는다. */
export function useRootLook(): { theme: string; isStill: boolean } {
  const theme = useSyncExternalStore(watchRoot, () => document.documentElement.dataset["theme"] ?? "light");
  const isStill = useSyncExternalStore(watchRoot, () => document.documentElement.dataset["motion"] === "reduce");
  const isForced = useSyncExternalStore(watchForced, () => matchMedia(FORCED).matches);
  return { theme: isForced ? `${theme} forced` : theme, isStill };
}

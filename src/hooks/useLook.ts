import { useLayoutEffect, useSyncExternalStore } from "react";
import type { Locale, Motion, Theme } from "../../docs/stage1/contracts/ipc.ts";

function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (onChange) => {
      const media = matchMedia(query);
      media.addEventListener("change", onChange);
      return () => media.removeEventListener("change", onChange);
    },
    () => matchMedia(query).matches,
  );
}

/** 언어, 밝기, 움직임을 문서에 적는다. CSS가 이것을 보고 색과 움직임을 고른다. 움직임을 줄였으면 참을 돌려준다. */
export function useLook({ locale, theme, motion }: { locale: Locale; theme: Theme; motion: Motion }): boolean {
  const isSystemDark = useMedia("(prefers-color-scheme: dark)");
  const isSystemStill = useMedia("(prefers-reduced-motion: reduce)");
  const isDark = theme === "dark" || (theme === "system" && isSystemDark);
  const isStill = motion === "reduced" || isSystemStill;
  useLayoutEffect(() => {
    const root = document.documentElement;
    root.lang = locale;
    root.dataset["theme"] = isDark ? "dark" : "light";
    root.dataset["motion"] = isStill ? "reduce" : "full";
  }, [locale, isDark, isStill]);
  return isStill;
}

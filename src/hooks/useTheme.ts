import { useSyncExternalStore } from "react";

const subscribe = (onChange: () => void): (() => void) => {
  const watch = new MutationObserver(onChange);
  watch.observe(document.documentElement, { attributeFilter: ["data-theme"] });
  return () => watch.disconnect();
};

/** The theme that useLook wrote on the document, for pictures that CSS cannot choose */
export const useTheme = (): "light" | "dark" => useSyncExternalStore(subscribe, () => (document.documentElement.dataset["theme"] === "dark" ? "dark" : "light"));

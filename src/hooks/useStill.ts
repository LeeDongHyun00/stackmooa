import { useCallback, useState, useSyncExternalStore } from "react";

const KEY = "arrows-stopped";

function readStopped(): boolean {
  try {
    return sessionStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

/** `useLook` writes it on the document: less motion, wished for by the system or in the settings. */
const isReduced = (): boolean => document.documentElement.dataset["motion"] === "reduce";
const listen = (onChange: () => void): (() => void) => {
  const watch = new MutationObserver(onChange);
  watch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-motion"] });
  return () => watch.disconnect();
};

/** Whether the arrows stand still, and the switch for it. The switch says nothing where less motion is wished for anyway. */
export function useStill(): { isStill: boolean; isStopped: boolean | null; onStop: () => void } {
  const isQuiet = useSyncExternalStore(listen, isReduced);
  const [isStopped, setIsStopped] = useState(readStopped);
  const onStop = useCallback(() => {
    setIsStopped(!isStopped);
    try {
      sessionStorage.setItem(KEY, isStopped ? "0" : "1");
    } catch {
      // Without a place to keep it, the choice holds until the screen is left.
    }
  }, [isStopped]);
  return { isStill: isQuiet || isStopped, isStopped: isQuiet ? null : isStopped, onStop };
}

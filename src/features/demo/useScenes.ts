import { useCallback, useEffect, useRef, useState } from "react";
import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { call, toAppError } from "../../ipc/client.ts";

/** After that the list counts as not readable, so that nobody waits for an answer that got lost. */
const READS_WITHIN_MS = 8000;

export interface Scenes {
  /** null until they are read */
  all: DemoSummary[] | null;
  isReading: boolean;
  problem: Message | null;
  retry: () => void;
}

type Read = Omit<Scenes, "retry">;

export function useScenes(): Scenes {
  const [read, setRead] = useState<Read>({ all: null, isReading: true, problem: null });
  const turn = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const ask = useCallback(() => {
    turn.current += 1;
    const mine = turn.current;
    const settle = (next: Read) => {
      if (mine !== turn.current) return;
      turn.current += 1;
      clearTimeout(timer.current);
      setRead(next);
    };
    const fail = (error: unknown) => settle({ all: null, isReading: false, problem: toAppError(error).message });
    clearTimeout(timer.current);
    timer.current = setTimeout(() => fail(null), READS_WITHIN_MS);
    call("demo_list", {}).then((all) => settle({ all, isReading: false, problem: null }), fail);
  }, []);
  useEffect(() => {
    ask();
    return () => {
      turn.current += 1;
      clearTimeout(timer.current);
    };
  }, [ask]);
  const retry = useCallback(() => {
    setRead((last) => ({ ...last, isReading: true }));
    ask();
  }, [ask]);
  return { ...read, retry };
}

/** The ordinary scene after this one. The last one leads to the first. Scenes for recording are not part of the round. */
export function sceneAfter(all: DemoSummary[], id: string): DemoSummary | undefined {
  const round = all.filter((one) => one.recording === null);
  return round[(round.findIndex((one) => one.id === id) + 1) % round.length];
}

import { useCallback, useState } from "react";
import type { Message } from "../../../docs/stage1/contracts/common.ts";
import { call, toAppError } from "../../ipc/client.ts";

/** The scene the first screen opens with. */
const FIRST_SCENE = "normal";

interface DemoOpening {
  look: "closed" | "starting" | "open";
  /** Why the demo did not start */
  problem: Message | null;
}

export interface DemoControl extends DemoOpening {
  start: () => void;
  stop: () => void;
}

const CLOSED: DemoOpening = { look: "closed", problem: null };

export function useDemo(): DemoControl {
  const [state, setState] = useState(CLOSED);
  const start = useCallback(() => {
    setState({ look: "starting", problem: null });
    call("demo_start", { scenarioId: FIRST_SCENE, recording: false }).then(
      () => setState({ look: "open", problem: null }),
      (error: unknown) => setState({ look: "closed", problem: toAppError(error).message }),
    );
  }, []);
  const stop = useCallback(() => {
    setState(CLOSED);
    // Leaving must always work. A demo that Rust failed to forget is replaced by the next one.
    call("demo_stop", {}).catch(() => undefined);
  }, []);
  return { ...state, start, stop };
}

import { useCallback, useEffect, useRef, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useHome } from "../../hooks/useHome.ts";
import { call, toAppError } from "../../ipc/client.ts";

/** The scene the first screen opens with. */
const FIRST_SCENE = "normal";

interface Asked {
  /** started: Rust runs the demo, but its first screen may still be on its way. */
  step: "closed" | "starting" | "started";
  problem: AppError | null;
}

export interface DemoControl {
  /** From the press until the first screen is here */
  isOpening: boolean;
  /** null while the demo is not open */
  snapshot: HomeSnapshot | null;
  /** Why the demo did not open */
  problem: AppError | null;
  start: () => void;
  stop: () => void;
}

const CLOSED: Asked = { step: "closed", problem: null };

export function useDemo(): DemoControl {
  const [{ step, problem: refused }, setAsked] = useState(CLOSED);
  const { snapshot, error } = useHome(step === "started" ? DEMO_SERVICE_ID : null);
  const problem = refused ?? error;

  // A new start waits until Rust has answered the stop before it. Otherwise a late stop would end the newer demo.
  const ending = useRef<Promise<unknown>>(Promise.resolve());
  const tellRustToStop = useCallback(() => {
    // A demo that Rust failed to forget is replaced by the next one.
    ending.current = call("demo_stop", {}).catch(() => undefined);
  }, []);
  // Rust started the demo, but the window cannot listen to it. It must not run on for nobody.
  useEffect(() => { if (error) tellRustToStop(); }, [error, tellRustToStop]);

  const start = useCallback(() => {
    setAsked({ step: "starting", problem: null });
    ending.current.then(() => call("demo_start", { scenarioId: FIRST_SCENE, recording: false })).then(
      () => setAsked({ step: "started", problem: null }),
      (reason: unknown) => setAsked({ step: "closed", problem: toAppError(reason) }),
    );
  }, []);
  const stop = useCallback(() => {
    // Leaving always works, whatever Rust answers.
    setAsked(CLOSED);
    tellRustToStop();
  }, [tellRustToStop]);
  return { isOpening: step !== "closed" && !snapshot && !problem, snapshot, problem, start, stop };
}

import { useRef, useState } from "react";
import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import { toAppError } from "../../ipc/client.ts";

export interface Command {
  isBusy: boolean;
  /** Why the last command was refused */
  error: AppError | null;
  /** Does nothing while the one before is still running. */
  run: (work: () => Promise<unknown>) => void;
}

/** Only sends commands. What has changed comes with the next snapshot. */
export function useCommand(): Command {
  const isRunning = useRef(false);
  const [state, setState] = useState<Omit<Command, "run">>({ isBusy: false, error: null });
  const run = (work: () => Promise<unknown>): void => {
    if (isRunning.current) return;
    isRunning.current = true;
    setState({ isBusy: true, error: null });
    const finish = (error: AppError | null): void => {
      isRunning.current = false;
      setState({ isBusy: false, error });
    };
    work().then(() => finish(null), (error: unknown) => finish(toAppError(error)));
  };
  return { ...state, run };
}

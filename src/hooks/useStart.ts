import { useCallback, useEffect, useState } from "react";
import type { AppError, AppStart } from "../../docs/stage1/contracts/ipc.ts";
import { call, toAppError } from "../ipc/client.ts";

export type StartState =
  | { kind: "reading" }
  | { kind: "ready"; start: AppStart }
  | { kind: "failed"; error: AppError; isRetrying: boolean };

/** 저장된 설정을 읽는다. 읽지 못하면 까닭과 함께 다시 해 볼 길을 준다. */
export function useStart(): { state: StartState; retry: () => void } {
  const [state, setState] = useState<StartState>({ kind: "reading" });
  const read = useCallback(() => {
    call("app_start", {}).then(
      (start) => setState({ kind: "ready", start }),
      (error: unknown) => setState({ kind: "failed", error: toAppError(error), isRetrying: false }),
    );
  }, []);
  useEffect(read, [read]);
  const retry = useCallback(() => {
    setState((now) => (now.kind === "failed" ? { ...now, isRetrying: true } : now));
    read();
  }, [read]);
  return { state, retry };
}

import { useCallback, useEffect, useRef, useState } from "react";
import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import type { TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { call, toAppError } from "../../ipc/client.ts";

interface Shown {
  detail: TargetDetail | null;
  /** Time of the screen when this answer was asked for */
  receivedAt: string;
  error: AppError | null;
}

export interface DetailState extends Shown {
  /** "Try again" was pressed, the answer is on its way. */
  isRetrying: boolean;
  retry: () => void;
}

/** Details of a place, asked for again with every new snapshot. When that fails, the last ones stay and it says so. An answer out of turn is dropped. */
export function useDetail(serviceId: string, target: string, asOf: string): DetailState {
  const [shown, setShown] = useState<Shown>({ detail: null, receivedAt: asOf, error: null });
  const [isRetrying, setIsRetrying] = useState(false);
  const asked = useRef(0);
  const answered = useRef(0);
  const ask = useCallback(() => {
    const turn = ++asked.current;
    const settle = (next: (before: Shown) => Shown): void => {
      if (turn < answered.current) return;
      answered.current = turn;
      setShown(next);
      setIsRetrying(false);
    };
    call("target_detail", { serviceId, target }).then(
      (detail) => settle(() => ({ detail, receivedAt: asOf, error: null })),
      (error: unknown) => settle((before) => ({ ...before, error: toAppError(error) })),
    );
  }, [serviceId, target, asOf]);
  useEffect(ask, [ask]);
  return { ...shown, isRetrying, retry: () => { setIsRetrying(true); ask(); } };
}

import { useCallback, useEffect, useRef, useState } from "react";
import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import type { TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { call, toAppError } from "../../ipc/client.ts";

interface Shown {
  detail: TargetDetail | null;
  /** 이 답을 물었을 때의 화면의 시각. 얼마 전 값인지는 이것과 견준다. */
  receivedAt: string;
  error: AppError | null;
}

export interface DetailState extends Shown {
  /** 다시 시도를 눌러 답을 기다린다. */
  isRetrying: boolean;
  retry: () => void;
}

/** 돌의 자세한 값. 새 화면이 오면 다시 묻고, 실패하면 앞의 값을 두고 실패했다고 알린다. 순서가 뒤바뀐 답은 버린다. */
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

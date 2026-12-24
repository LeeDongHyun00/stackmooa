import { useRef, useState } from "react";
import type { AppError } from "../../../docs/stage1/contracts/ipc.ts";
import { toAppError } from "../../ipc/client.ts";

export interface Command {
  isBusy: boolean;
  /** 마지막에 부른 명령이 거절된 까닭 */
  error: AppError | null;
  /** 앞의 명령이 끝나지 않았으면 아무것도 하지 않는다. */
  run: (work: () => Promise<unknown>) => void;
}

/** 명령을 부르기만 한다. 바뀐 모습은 다음 HomeSnapshot이 알려 준다. */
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

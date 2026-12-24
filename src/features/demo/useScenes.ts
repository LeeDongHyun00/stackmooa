import { useCallback, useEffect, useState } from "react";
import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { call, toAppError } from "../../ipc/client.ts";

export interface Scenes {
  /** null until they are read */
  all: DemoSummary[] | null;
  problem: Message | null;
  retry: () => void;
}

export function useScenes(): Scenes {
  const [read, setRead] = useState<Pick<Scenes, "all" | "problem">>({ all: null, problem: null });
  const retry = useCallback(() => {
    call("demo_list", {}).then(
      (all) => setRead({ all, problem: null }),
      (error: unknown) => setRead({ all: null, problem: toAppError(error).message }),
    );
  }, []);
  useEffect(retry, [retry]);
  return { ...read, retry };
}

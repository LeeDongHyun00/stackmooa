import { useCallback, useEffect, useRef, useState } from "react";
import type { AppError, Connection } from "../../../docs/stage1/contracts/ipc.ts";
import { call, listenTo, toAppError } from "../../ipc/client.ts";

export interface ConnectionsState {
  /** null until the first answer, and while they can't be read: an old list could show a token that is gone */
  all: Connection[] | null;
  error: AppError | null;
  refresh: () => void;
}

/** The saved connections. They are read again whenever Rust says that one has changed. */
export function useConnections(): ConnectionsState {
  const [state, setState] = useState<Omit<ConnectionsState, "refresh">>({ all: null, error: null });
  const turn = useRef(0);
  const refresh = useCallback(() => {
    turn.current += 1;
    const mine = turn.current;
    call("connection_list", {}).then(
      (all) => { if (mine === turn.current) setState({ all, error: null }); },
      (why: unknown) => { if (mine === turn.current) setState({ all: null, error: toAppError(why) }); },
    );
  }, []);
  useEffect(() => {
    refresh();
    const stop = listenTo("connection-changed", refresh);
    return () => {
      turn.current += 1;
      stop();
    };
  }, [refresh]);
  return { ...state, refresh };
}

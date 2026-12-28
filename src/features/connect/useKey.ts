import { useCallback, useEffect, useRef, useState } from "react";
import type { AppError, Connection, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import { call, toAppError } from "../../ipc/client.ts";
import type { Provider } from "./providers.ts";

export interface KeyState {
  page: "make" | "paste" | "answer";
  /** The last answer of the provider, also one that says no */
  check: ConnectionCheck | null;
  /** Why there is no answer, or why the token was not saved */
  error: AppError | null;
  isBusy: boolean;
}

export interface KeyControl extends KeyState {
  go: (page: KeyState["page"]) => void;
  tryOut: (token: string) => void;
  save: (expiresAt: string | null) => void;
}

const FIRST: KeyState = { page: "make", check: null, error: null, isBusy: false };

/**
 * One token, from making it to keeping it. The window hands the token to Rust once and forgets it: from then on it only has the name of the check.
 * With `replaces`, the new token takes the place of the one of that connection.
 */
export function useKey(provider: Provider, replaces: string | null, onSaved: (connection: Connection) => void): KeyControl {
  const [state, setState] = useState(FIRST);
  // An answer counts only for the page that asked for it.
  const turn = useRef(0);
  useEffect(() => () => { turn.current += 1; }, []);

  const ask = useCallback(<Value,>(work: Promise<Value>, then: (value: Value) => void, isNewToken = false) => {
    turn.current += 1;
    const mine = turn.current;
    setState((now) => ({ ...now, check: isNewToken ? null : now.check, error: null, isBusy: true }));
    work.then(
      (value) => { if (mine === turn.current) then(value); },
      (why: unknown) => {
        if (mine !== turn.current) return;
        const error = toAppError(why);
        // The check is over ten minutes old. Only the token itself can begin a new one.
        const page = error.code === "expired" ? "paste" : null;
        setState((now) => ({ ...now, page: page ?? now.page, check: page ? null : now.check, error, isBusy: false }));
      },
    );
  }, []);

  const go = useCallback((page: KeyState["page"]) => {
    turn.current += 1;
    setState({ ...FIRST, page });
  }, []);
  const tryOut = useCallback((token: string) => {
    ask(call("connection_check", { provider, token }), (check) => setState({ page: check.ok ? "answer" : "paste", check, error: null, isBusy: false }), true);
  }, [ask, provider]);
  const checkId = state.check?.checkId ?? null;
  const save = useCallback((expiresAt: string | null) => {
    if (checkId === null) return;
    ask(replaces === null ? call("connection_save", { checkId, expiresAt }) : call("connection_replace", { connectionId: replaces, checkId, expiresAt }), onSaved);
  }, [ask, checkId, replaces, onSaved]);
  return { ...state, go, tryOut, save };
}

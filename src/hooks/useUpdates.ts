import { useCallback, useEffect, useState } from "react";
import type { Message } from "../../docs/stage1/contracts/common.ts";
import { call, listenTo, toAppError } from "../ipc/client.ts";

interface UpdateState {
  /** 받아 둔 판의 번호. 없으면 null */
  ready: string | null;
  look: "idle" | "checking" | "latest" | "failed";
  isInstalling: boolean;
  /** 확인하거나 설치하지 못한 까닭 */
  problem: Message | null;
}

export interface UpdateControl extends UpdateState {
  check: () => void;
  install: () => void;
}

const NOT_VERIFIED = "error.update_not_verified";
const NOTHING: UpdateState = { ready: null, look: "idle", isInstalling: false, problem: null };

export function useUpdates(): UpdateControl {
  const [state, setState] = useState(NOTHING);
  const patch = useCallback((change: Partial<UpdateState>) => setState((now) => ({ ...now, ...change })), []);

  useEffect(() => {
    let isOn = true;
    const stops = [
      listenTo("update-ready", ({ version }) => patch({ ready: version, look: "idle", problem: null })),
      listenTo("update-withdrawn", () => patch({ ready: null, problem: null })),
    ];
    // 웹뷰는 오래 숨기면 없어졌다가 다시 만들어진다. 그사이 받아 둔 것이 있는지 한 번 묻는다.
    // 사용자가 시킨 일이 아니라서 실패는 말하지 않는다. 까닭은 Rust가 앱 로그에 적는다.
    // 서명이 맞지 않는 것만은 기다려도 풀리지 않고 다시 설치해야 해서 말한다.
    call("update_check", {}).then((found) => { if (isOn && found) patch({ ready: found.version }); }, (error: unknown) => {
      const { message } = toAppError(error);
      if (isOn && message.key === NOT_VERIFIED) patch({ problem: message });
    });
    return () => {
      isOn = false;
      stops.forEach((stop) => stop());
    };
  }, [patch]);

  const check = useCallback(() => {
    patch({ look: "checking", problem: null });
    call("update_check", {}).then(
      (found) => patch(found ? { ready: found.version, look: "idle" } : { ready: null, look: "latest" }),
      (error: unknown) => patch({ look: "failed", problem: toAppError(error).message }),
    );
  }, [patch]);

  // 설치되면 앱이 꺼졌다 켜지므로 성공한 뒤의 일은 없다.
  const install = useCallback(() => {
    patch({ isInstalling: true, problem: null });
    call("update_install", {}).catch((error: unknown) => {
      const { code, message } = toAppError(error);
      patch({ isInstalling: false, problem: message, ...(code === "not_found" ? { ready: null, look: "idle" as const } : {}) });
    });
  }, [patch]);

  return { ...state, check, install };
}

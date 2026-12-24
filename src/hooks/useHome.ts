import { useEffect, useState } from "react";
import type { AppError } from "../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { call, channelTo, toAppError } from "../ipc/client.ts";

export interface HomeState {
  /** 첫 화면이 오기 전에는 null */
  snapshot: HomeSnapshot | null;
  /** 구독하지 못한 까닭. 말하지 않으면 화면이 빈 채로 멈춘 것처럼 보인다. */
  error: AppError | null;
}

const WAITING: HomeState = { snapshot: null, error: null };

/** Rust가 밀어 주는 홈 화면. 바뀔 때마다 전체가 다시 온다. 볼 서비스가 없으면(null) 구독하지 않는다. */
export function useHome(serviceId: string | null): HomeState {
  const [latest, setLatest] = useState({ serviceId, state: WAITING });
  useEffect(() => {
    if (serviceId === null) return undefined;
    let isOn = true;
    const keep = (state: HomeState): void => { if (isOn) setLatest({ serviceId, state }); };
    const updates = channelTo<HomeSnapshot>((snapshot) => keep({ snapshot, error: null }));
    call("home_subscribe", { serviceId, updates }).catch((error: unknown) => keep({ snapshot: null, error: toAppError(error) }));
    return () => {
      isOn = false;
      setLatest({ serviceId, state: WAITING });
    };
  }, [serviceId]);
  return latest.serviceId === serviceId ? latest.state : WAITING;
}

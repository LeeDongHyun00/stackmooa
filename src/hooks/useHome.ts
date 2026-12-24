import { useEffect, useRef, useState } from "react";
import type { AppError } from "../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { call, channelTo, toAppError } from "../ipc/client.ts";

export interface HomeState {
  /** 첫 화면이 오기 전에는 null */
  snapshot: HomeSnapshot | null;
  /** 구독하지 못했거나 화면이 오지 않는 까닭. 앞서 온 화면이 있으면 그 화면과 함께 남는다. */
  error: AppError | null;
}

/** Rust는 1초에 한 번까지 보낸다. 이보다 늦으면 오다가 사라진 것으로 본다. */
const LATE_MS = 2500;
/** 이만큼 다시 물어도 오지 않으면 말한다. 보이는 화면이 있으면 그 뒤로도 계속 묻는다. */
const TELL_AFTER = 3;

const WAITING: HomeState = { snapshot: null, error: null };

/**
 * Rust가 밀어 주는 홈 화면. 바뀔 때마다 전체가 다시 온다. 볼 서비스가 없으면(null) 구독하지 않는다.
 *
 * 큰 화면(8KB부터)은 Tauri가 다른 길로 보내고, 거기서 사라지면 Rust도 모른다. 채널은 빠진 번호를 기다리느라 그 뒤의 화면도 모두 붙잡아 둔다.
 * 그래서 새 화면이 온다는 소식(news가 새 값으로 바뀐다) 뒤에 화면이 오지 않으면 새 채널로 다시 구독한다. 구독하면 마지막 화면이 바로 온다.
 */
export function useHome(serviceId: string | null, news: unknown = null): HomeState {
  const [latest, setLatest] = useState({ serviceId, state: WAITING });
  const [asked, setAsked] = useState(0);
  const arrived = useRef(0);
  const missed = useRef(0);
  const isShown = useRef(false);
  /** 보일 화면 없이 실패했다. 까닭을 보고 다시 여는 것은 사용자가 정한다. */
  const isOver = useRef(false);

  useEffect(() => () => {
    missed.current = 0;
    isShown.current = false;
    isOver.current = false;
    setLatest({ serviceId, state: WAITING });
  }, [serviceId]);

  useEffect(() => {
    if (serviceId === null) return undefined;
    let isOn = true;
    const fail = (reason: unknown): void => {
      if (!isOn) return;
      isOver.current = !isShown.current;
      setLatest((last) => ({ serviceId, state: { snapshot: last.serviceId === serviceId ? last.state.snapshot : null, error: toAppError(reason) } }));
    };
    const updates = channelTo<HomeSnapshot>((snapshot) => {
      if (!isOn) return;
      arrived.current += 1;
      missed.current = 0;
      isShown.current = true;
      isOver.current = false;
      setLatest({ serviceId, state: { snapshot, error: null } });
    });
    call("home_subscribe", { serviceId, updates }).catch(fail);
    if (missed.current >= TELL_AFTER) fail(null);
    return () => { isOn = false; };
  }, [serviceId, asked]);

  useEffect(() => {
    if (serviceId === null) return undefined;
    const before = arrived.current;
    const timer = setTimeout(() => {
      if (arrived.current !== before || isOver.current) return;
      missed.current += 1;
      setAsked((times) => times + 1);
    }, LATE_MS);
    return () => clearTimeout(timer);
  }, [serviceId, asked, news]);

  return latest.serviceId === serviceId ? latest.state : WAITING;
}

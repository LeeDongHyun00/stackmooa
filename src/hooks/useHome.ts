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

/** 한 서비스를 보는 동안의 일. 화면에 그리지 않는 것만 둔다. */
interface Watch {
  /** 구독한 횟수. 구독마다 채널이 새로 생긴다. */
  asked: number;
  /** 화면이 온 구독 가운데 가장 나중 것 */
  heard: number;
  arrived: number;
  /** 화면이 오지 않아 다시 물은 횟수 */
  missed: number;
  /** 보일 화면 없이 실패했다. 뒤늦게 와도 받지 않는다. 다시 여는 것은 사용자가 정한다. */
  isOver: boolean;
}

const WAITING: HomeState = { snapshot: null, error: null };

/**
 * Rust가 밀어 주는 홈 화면. 바뀔 때마다 전체가 다시 온다. 볼 서비스가 없으면(null) 구독하지 않는다.
 *
 * 큰 화면(8KB부터)은 Tauri가 다른 길로 보내고, 거기서 사라지면 Rust도 모른다. 채널은 빠진 번호를 기다리느라 그 뒤의 화면도 모두 붙잡아 둔다.
 * 그래서 새 화면이 온다는 소식(news가 새 값으로 바뀐다) 뒤에 화면이 오지 않으면 새 채널로 다시 구독한다. 구독하면 마지막 화면이 바로 온다.
 * 앞의 화면이 소식보다 늦게 오고 새 화면만 사라지면 알아채지 못한다. 다음 소식 때 바로잡힌다.
 */
export function useHome(serviceId: string | null, news: unknown = null): HomeState {
  const [latest, setLatest] = useState({ serviceId, state: WAITING });
  const [turn, setTurn] = useState(0);
  const watch = useRef<Watch | null>(null);

  useEffect(() => {
    watch.current = { asked: 0, heard: 0, arrived: 0, missed: 0, isOver: false };
    return () => {
      watch.current = null;
      setLatest({ serviceId, state: WAITING });
    };
  }, [serviceId]);

  useEffect(() => {
    const mine = watch.current;
    if (serviceId === null || !mine) return;
    mine.asked += 1;
    const number = mine.asked;
    const isOn = (): boolean => watch.current === mine && !mine.isOver;
    const fail = (reason: unknown): void => {
      if (!isOn() || number !== mine.asked) return;
      mine.isOver = mine.arrived === 0;
      setLatest((last) => ({ serviceId, state: { snapshot: last.serviceId === serviceId ? last.state.snapshot : null, error: toAppError(reason) } }));
    };
    if (mine.missed >= TELL_AFTER) fail(null);
    if (!isOn()) return;
    // 늦었을 뿐인 화면은 앞의 채널로 와도 받는다. 더 새로운 채널로 온 뒤에는 받지 않는다.
    const updates = channelTo<HomeSnapshot>((snapshot) => {
      if (!isOn() || number < mine.heard) return;
      mine.heard = number;
      mine.arrived += 1;
      mine.missed = 0;
      setLatest({ serviceId, state: { snapshot, error: null } });
    });
    call("home_subscribe", { serviceId, updates }).catch(fail);
  }, [serviceId, turn]);

  useEffect(() => {
    const mine = watch.current;
    if (serviceId === null || !mine) return undefined;
    const before = mine.arrived;
    const timer = setTimeout(() => {
      if (mine.arrived !== before || mine.isOver) return;
      mine.missed += 1;
      setTurn((last) => last + 1);
    }, LATE_MS);
    return () => clearTimeout(timer);
  }, [serviceId, turn, news]);

  return latest.serviceId === serviceId ? latest.state : WAITING;
}

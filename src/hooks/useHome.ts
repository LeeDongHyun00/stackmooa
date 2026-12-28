import { useCallback, useEffect, useRef, useState } from "react";
import type { AppError, HomeUpdate } from "../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { call, channelTo, toAppError } from "../ipc/client.ts";

export interface HomeState {
  /** 가장 새로운 화면과 그 번호. 첫 화면이 오기 전에는 null */
  update: HomeUpdate | null;
  /** 보일 화면 없이 실패한 까닭. 다시 여는 것은 사용자가 정한다. */
  error: AppError | null;
  /** 와야 할 것이 오지 않아 다시 묻고 있으면 참. 보이는 화면은 옛것일 수 있다. */
  isLate: boolean;
  /** How old the newest picture is, as of the last question or answer. Only for the own service, where the picture ages. */
  ageMs: number;
  /** 마지막 화면과 소식을 다시 보내 달라고 한다. 번호로는 알 수 없는 것이 빠졌을 때 쓴다. */
  askAgain: () => void;
}

/** Rust는 스스로 바뀐 화면을 1초에 한 번까지 보낸다. 이보다 늦으면 오다가 사라진 것으로 본다. */
const LATE_MS = 2500;
/** 보일 화면도 없이 이만큼 다시 물어도 오지 않으면 그만둔다. */
const GIVE_UP_AFTER = 3;
/** Without a number to compare with, a picture that got lost can only be found by asking again. */
const ASK_AGAIN_MS = 15_000;
/** Rust makes a new picture of the own service at least once a minute. One it only repeats is old after this. */
const OLD_MS = 180_000;
/** One answer may get lost. Two in a row are no accident. */
const SILENT_TIMES = 2;
/** Rust tells of a clock that is wrong by more than this. A smaller difference can't be told from age. */
const CLOCK_SLACK_MS = 120_000;

interface Newest {
  snapshot: HomeSnapshot;
  /** On the clock of this PC, which goes on while the PC sleeps */
  wallMs: number;
  /** On a clock that nobody can set back */
  steadyMs: number;
}

/** Whoever subscribes gets the last picture, and that may have been made long before it came. */
function ageOf({ snapshot, wallMs, steadyMs }: Newest): number {
  const sinceItCame = Math.max(Date.now() - wallMs, performance.now() - steadyMs);
  const sinceItWasMade = Date.now() - (snapshot.monitor.clockSkewSec ?? 0) * 1000 - Date.parse(snapshot.asOf);
  return sinceItWasMade > sinceItCame + CLOCK_SLACK_MS ? sinceItWasMade : sinceItCame;
}

/** 한 서비스를 보는 동안의 일. 화면에 그리지 않는 것만 둔다. */
interface Watch {
  asked: number;
  /** 온 화면 가운데 가장 큰 번호 */
  picture: number;
  /** 화면이 오지 않아 다시 물은 횟수 */
  missed: number;
  /** The newest question that a picture came back for */
  heard: number;
  /** Rust has no picture of the own service yet. That is only told once it lasts. */
  none: AppError | null;
  /** The newest picture and when it came */
  newest: Newest | null;
  /** 보일 화면 없이 실패했다. 뒤늦게 와도 받지 않는다. */
  isOver: boolean;
}

const WAITING = { update: null, error: null };

/**
 * Rust가 밀어 주는 홈 화면. 바뀔 때마다 전체가 다시 온다. 볼 서비스가 없으면(null) 구독하지 않는다.
 *
 * 큰 화면(8KB부터)은 Tauri가 다른 길로 보내고, 거기서 사라지면 Rust도 모른다. 채널은 빠진 번호를 기다리느라 그 뒤의 화면도 모두 붙잡아 둔다.
 * 그래서 있어야 할 화면(wanted)의 번호를 알면 온 것과 비교하고, 다르면 새 채널로 다시 구독한다. 구독하면 마지막 화면이 바로 온다.
 * 온 것이 더 새로우면 사라진 것은 번호를 알리는 소식이다. 그때도 다시 구독하면 Rust가 소식을 한 번 더 보낸다.
 *
 * Without `wanted`, as for the own service, it asks again from time to time and never gives up: `error` then only says that nothing has come yet.
 */
export function useHome(serviceId: string | null, wanted: number | null = null): HomeState {
  const [latest, setLatest] = useState<{ serviceId: string | null; state: Pick<HomeState, "update" | "error"> }>({ serviceId, state: WAITING });
  const [turn, setTurn] = useState(0);
  const [isLate, setIsLate] = useState(false);
  const [ageMs, setAgeMs] = useState(0);
  const watch = useRef<Watch | null>(null);
  const { update, error } = latest.serviceId === serviceId ? latest.state : WAITING;
  const picture = update?.picture ?? null;
  const isOnItsOwn = wanted === null;
  const isMissing = serviceId !== null && !isOnItsOwn && !error && (picture === null || (wanted !== null && picture !== wanted));

  const judge = useCallback((mine: Watch): void => {
    if (!mine.newest) return;
    const age = ageOf(mine.newest);
    setAgeMs(age);
    setIsLate(age > OLD_MS || mine.missed >= SILENT_TIMES);
  }, []);

  useEffect(() => {
    watch.current = { asked: 0, picture: 0, missed: 0, heard: 0, none: null, newest: null, isOver: false };
    return () => {
      watch.current = null;
      setIsLate(false);
      setAgeMs(0);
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
      // 보이는 화면이 있으면 그대로 두고 계속 묻는다.
      if (!isOn() || number !== mine.asked || mine.picture > 0) return;
      mine.isOver = !isOnItsOwn;
      const error = toAppError(reason);
      if (reason !== null) mine.none = isOnItsOwn && error.code === "not_found" ? error : null;
      if (mine.none !== null && mine.missed < GIVE_UP_AFTER) return;
      // Why Rust said no tells more than that nothing came.
      setLatest((last) => (reason === null && last.serviceId === serviceId && last.state.error ? last : { serviceId, state: { update: null, error } }));
    };
    if (mine.missed >= GIVE_UP_AFTER) fail(mine.none);
    if (!isOn()) return;
    // 어느 채널로 오든 더 새로운 화면만 받는다.
    const updates = channelTo<HomeUpdate>((next) => {
      if (!isOn()) return;
      mine.heard = Math.max(mine.heard, number);
      const isNew = next.picture > mine.picture;
      if (isNew) mine.newest = { snapshot: next.snapshot, wallMs: Date.now(), steadyMs: performance.now() };
      mine.missed = isOnItsOwn ? 0 : mine.missed;
      // The same one again shows that Rust answers, not that it still looks.
      if (isOnItsOwn) judge(mine);
      if (!isNew) return;
      mine.picture = next.picture;
      setLatest({ serviceId, state: { update: next, error: null } });
    });
    call("home_subscribe", { serviceId, updates }).catch(fail);
  }, [serviceId, turn, isOnItsOwn, judge]);

  // Whoever subscribes gets the last picture at once. If not even that comes, the one on the screen may be old.
  useEffect(() => {
    const mine = watch.current;
    if (serviceId === null || !isOnItsOwn || !mine) return undefined;
    const isStarting = mine.picture === 0 && mine.missed < GIVE_UP_AFTER;
    const timer = setTimeout(() => {
      mine.missed = mine.heard < mine.asked ? mine.missed + 1 : 0;
      judge(mine);
      setTurn((last) => last + 1);
    }, isStarting ? LATE_MS : ASK_AGAIN_MS);
    return () => clearTimeout(timer);
  }, [serviceId, isOnItsOwn, turn, judge]);

  // After a sleep, or with the window back in sight, nobody should read the old picture until the next question is due.
  useEffect(() => {
    if (serviceId === null || !isOnItsOwn) return undefined;
    const look = (): void => {
      if (document.visibilityState !== "visible" || !watch.current) return;
      judge(watch.current);
      setTurn((last) => last + 1);
    };
    document.addEventListener("visibilitychange", look);
    window.addEventListener("focus", look);
    return () => {
      document.removeEventListener("visibilitychange", look);
      window.removeEventListener("focus", look);
    };
  }, [serviceId, isOnItsOwn, judge]);

  // 새 소식이 더 와도 처음 빠진 때부터 잰다. 그러지 않으면 소식이 잇달아 오는 동안 다시 묻지 못한다.
  useEffect(() => {
    if (!isMissing) return undefined;
    const timer = setTimeout(() => {
      if (watch.current) watch.current.missed += 1;
      setIsLate(true);
      setTurn((last) => last + 1);
    }, LATE_MS);
    return () => clearTimeout(timer);
  }, [isMissing, picture, turn]);
  useEffect(() => (isMissing ? () => setIsLate(false) : undefined), [serviceId, isMissing]);

  const askAgain = useCallback(() => setTurn((last) => last + 1), []);
  return { update, error, isLate: isLate && (isMissing || isOnItsOwn), ageMs, askAgain };
}

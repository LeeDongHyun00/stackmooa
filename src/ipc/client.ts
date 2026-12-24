// 앱의 명령을 부르고 이벤트를 듣는 하나뿐인 자리. 창을 다루는 것은 window.ts가 한다. 이름과 모양은 계약(docs/stage1/contracts/ipc.ts)이 정한다.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ERROR_CODES, type AppError, type AppEvents, type Call } from "../../docs/stage1/contracts/ipc.ts";

const INTERNAL: AppError = { code: "internal", message: { key: "error.internal" }, retryable: true, reason: null };

function isAppError(error: unknown): error is AppError {
  if (typeof error !== "object" || error === null || !("code" in error && "message" in error)) return false;
  return (ERROR_CODES as readonly unknown[]).includes(error.code);
}

/** Tauri가 스스로 거절하면(권한, 인자) 글자만 온다. 화면에는 정해진 모양의 오류만 보인다. */
export const toAppError = (error: unknown): AppError => (isAppError(error) ? error : INTERNAL);

export const call: Call = async (name, args) => {
  try {
    return await invoke(name, args);
  } catch (error) {
    throw toAppError(error);
  }
};

/** 듣기를 그만두는 함수를 돌려준다. 등록이 끝나기 전에 불러도 된다. */
export function listenTo<Name extends keyof AppEvents>(name: Name, work: (payload: AppEvents[Name]) => void): () => void {
  let isOn = true;
  const registered = listen<AppEvents[Name]>(name, ({ payload }) => {
    if (isOn) work(payload);
  });
  return () => {
    isOn = false;
    registered.then((stop) => stop(), () => undefined);
  };
}

/** 명령의 인자로 넘기면 Rust가 여기로 계속 보낸다. */
export const channelTo = <Value>(work: (value: Value) => void): Channel<Value> => new Channel(work);

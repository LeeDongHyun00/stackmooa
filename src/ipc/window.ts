// 창을 다루는 하나뿐인 자리. Windows에서는 운영체제의 제목 표시줄을 없애고(window.rs) 버튼을 앱이 그린다.

import { getCurrentWindow } from "@tauri-apps/api/window";

export type WindowAction = "minimize" | "toggleMaximize" | "close";

/** window.rs의 decorations와 같은 규칙이다. macOS는 운영체제의 틀을 그대로 쓴다. */
export const hasOwnFrame = (): boolean => navigator.userAgent.includes("Windows");

/** 실패하면 창이 그대로라 눈에 보이고, 다시 누르면 된다. 권한이 빠지는 실수는 시험의 흉내 낸 Rust(test/rust.ts)가 main.json을 보고 잡는다. */
export function controlWindow(action: WindowAction): void {
  getCurrentWindow()[action]().catch(() => undefined);
}

/** 최대화했는지를 지금, 그리고 창의 크기가 바뀔 때마다 알린다. 그만두는 함수를 돌려준다. */
export function watchMaximized(tell: (isMaximized: boolean) => void): () => void {
  let isOn = true;
  const look = (): void => {
    getCurrentWindow().isMaximized().then((isMaximized) => { if (isOn) tell(isMaximized); }, () => undefined);
  };
  look();
  addEventListener("resize", look);
  return () => {
    isOn = false;
    removeEventListener("resize", look);
  };
}

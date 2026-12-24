// 시작 화면을 처음부터 다 보일지 정한다. 잃어버려도 로고가 한 번 더 움직일 뿐이라 웹뷰의 저장소면 된다.
const KEY = "opened";

export function isFirstOpen(): boolean {
  try {
    return localStorage.getItem(KEY) === null;
  } catch {
    return false;
  }
}

/** 오래 숨겨 없앤 창을 트레이에서 다시 연 것이면 참. 앱은 이미 켜져 있었으므로 시작 화면이 없다(window.rs의 PAGE_AGAIN). */
export const isReopened = (): boolean => location.hash === "#again";

export function rememberOpened(): void {
  try {
    localStorage.setItem(KEY, "1");
  } catch {
    // 적지 못하면 다음에도 처음처럼 보인다.
  }
}

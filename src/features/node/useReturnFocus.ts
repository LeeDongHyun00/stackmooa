import { useEffect, useLayoutEffect, useRef } from "react";

const stoneOf = (target: string): HTMLElement | null => document.querySelector(`[data-node="${CSS.escape(target)}"]`);

/**
 * 닫히면 연 것으로 초점을 돌린다. 브라우저도 돌려 주지만, 판이 닫히지 않고 화면에서 사라지면 돌려 주지 않는다.
 * 연 버튼이 그사이 없어졌으면 같은 곳의 돌로 간다.
 */
export function useReturnFocus(target: string): void {
  const opener = useRef<Element | null>(null);
  // 판이 초점을 가져가기 전에 적어 둔다.
  useLayoutEffect(() => { opener.current ??= document.activeElement; }, []);
  useEffect(() => () => {
    // 판이 화면에서 빠진 뒤에 본다.
    queueMicrotask(() => {
      if (document.activeElement !== null && document.activeElement !== document.body) return;
      const back = opener.current?.isConnected && opener.current !== document.body ? opener.current : stoneOf(target);
      if (back instanceof HTMLElement) back.focus();
    });
  }, [target]);
}

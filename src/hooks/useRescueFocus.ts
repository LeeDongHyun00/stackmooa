import { useLayoutEffect, useRef } from "react";

/** 초점이 있던 버튼이 화면에서 사라지면 키보드로 이어 갈 자리를 잃는다. 사라진 때에만 다른 자리로 옮긴다. */
export function useRescueFocus(isShown: boolean, focusElsewhere: () => void): void {
  const wasShown = useRef(isShown);
  useLayoutEffect(() => {
    const isGone = wasShown.current && !isShown;
    wasShown.current = isShown;
    if (isGone && document.activeElement === document.body) focusElsewhere();
  });
}

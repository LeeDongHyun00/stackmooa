import { useCallback, useEffect, useState } from "react";
import { call, listenTo } from "../ipc/client.ts";

/**
 * 창을 처음 닫은 뒤 "닫아도 켜져 있어요"를 창 안에서 보인다(D-1). 운영체제 알림은 뜨지 않을 수 있다.
 * 확인을 눌러 Rust가 적을 때까지, 창을 다시 열 때마다 보인다.
 */
export function useStillOpen(isWaiting: boolean): { isShown: boolean; dismiss: () => void } {
  const [isShown, setIsShown] = useState(isWaiting);
  useEffect(() => listenTo("still-open", () => setIsShown(true)), []);
  const dismiss = useCallback(() => {
    setIsShown(false);
    call("still_open_seen", {}).catch(() => undefined);
  }, []);
  return { isShown, dismiss };
}

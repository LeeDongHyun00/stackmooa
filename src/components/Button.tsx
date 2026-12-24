import type { ReactNode } from "react";

interface ButtonProps {
  children: ReactNode;
  onPress: () => void;
  /** main은 한 자리에 하나만 둔다. */
  look?: "main" | "normal";
  /** 하던 일이 끝나지 않았으면 참. 눌러도 되풀이하지 않는다. disabled와 달리 키보드 초점을 잃지 않는다. */
  isBusy?: boolean;
}

export function Button({ children, onPress, look = "normal", isBusy = false }: ButtonProps) {
  return (
    <button type="button" className={look === "main" ? "button main" : "button"} aria-disabled={isBusy} aria-busy={isBusy} onClick={isBusy ? undefined : onPress}>
      {children}
    </button>
  );
}

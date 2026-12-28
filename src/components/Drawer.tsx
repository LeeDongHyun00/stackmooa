import { type ReactNode, useEffect, useId, useRef } from "react";
import { useSpeech } from "../i18n/texts.ts";
import { hasOwnFrame } from "../ipc/window.ts";
import { Button } from "./Button.tsx";
import { WindowControls } from "./WindowControls.tsx";

interface DrawerProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
}

/** 오른쪽에서 열리는 판. dialog라서 초점이 안에 머물고, Esc로 닫히고, 닫으면 눌렀던 버튼으로 초점이 돌아간다. */
export function Drawer({ title, onClose, children }: DrawerProps) {
  const { t } = useSpeech();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => {
    dialog.current?.showModal();
    // 창이 작아 스크롤되면 브라우저가 이름 없는 스크롤 상자에 초점을 준다.
    dialog.current?.querySelector("button")?.focus();
  }, []);
  // A drawer can stand in another one. React hands its end on to the outer one, which has to stay.
  return (
    <dialog ref={dialog} className="drawer" aria-labelledby={titleId} onClose={(event) => { event.stopPropagation(); onClose(); }}>
      <div className="drawer-body">
        <header>
          <h2 id={titleId} className="title">{title}</h2>
          <Button onPress={() => dialog.current?.close()}>{t("action.close")}</Button>
        </header>
        {children}
      </div>
      {/* 판이 열리면 뒤의 창 버튼은 눌리지 않으므로 같은 자리에 하나 더 둔다. 첫 초점을 가져가지 않게 뒤에 적고 CSS로 위에 올린다. */}
      {hasOwnFrame() && <div className="drawer-bar" data-tauri-drag-region><WindowControls /></div>}
    </dialog>
  );
}

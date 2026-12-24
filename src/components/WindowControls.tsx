import { useEffect, useState } from "react";
import { type TextKey, useSpeech } from "../i18n/texts.ts";
import { controlWindow, hasOwnFrame, watchMaximized, type WindowAction } from "../ipc/window.ts";

/** 10칸 안의 선 */
const LINES = {
  minimize: "M0 5.5h10",
  maximize: "M.5 .5h9v9h-9z",
  restore: "M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2",
  close: "M.5 .5l9 9M9.5 .5l-9 9",
};

/** 창의 오른쪽 위에 놓이는 최소화, 최대화, 닫기. 제목 표시줄이 있는 운영체제에서는 그리지 않는다. */
export function WindowControls() {
  return hasOwnFrame() ? <Controls /> : null;
}

function Controls() {
  const [isMaximized, setIsMaximized] = useState(false);
  useEffect(() => watchMaximized(setIsMaximized), []);
  return (
    <div className="window-controls">
      <Control label="window.minimize" line={LINES.minimize} action="minimize" />
      <Control label={isMaximized ? "window.restore" : "window.maximize"} line={isMaximized ? LINES.restore : LINES.maximize} action="toggleMaximize" />
      <Control label="window.close" line={LINES.close} action="close" />
    </div>
  );
}

function Control({ label, line, action }: { label: TextKey; line: string; action: WindowAction }) {
  const { t } = useSpeech();
  return (
    <button type="button" className="window-control" data-action={action} aria-label={t(label)} title={t(label)} onClick={() => controlWindow(action)}>
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d={line} /></svg>
    </button>
  );
}

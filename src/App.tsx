import { useCallback, useMemo, useRef, useState } from "react";
import type { Settings } from "../docs/stage1/contracts/ipc.ts";
import { isFirstOpen, isReopened, rememberOpened } from "./first-open.ts";
import { WindowControls } from "./components/WindowControls.tsx";
import { useLook } from "./hooks/useLook.ts";
import { useRescueFocus } from "./hooks/useRescueFocus.ts";
import { useSettings } from "./hooks/useSettings.ts";
import { useStart } from "./hooks/useStart.ts";
import { guessLocale, SpeechContext, speechFor } from "./i18n/texts.ts";
import { Ready } from "./screens/Ready.tsx";
import { Splash } from "./screens/Splash.tsx";
import { StartFailed } from "./screens/StartFailed.tsx";

/** 저장된 설정을 읽기 전과 읽지 못했을 때 쓴다. */
const BEFORE_READING: Settings = { locale: guessLocale(navigator.language), theme: "system", motion: "system", autostart: false, osNotifications: false, edgeWindow: false };

export function App() {
  const { state, retry } = useStart();
  const control = useSettings(state.kind === "ready" ? state.start.settings : BEFORE_READING);
  const { locale } = control.settings;
  const speech = useMemo(() => speechFor(locale), [locale]);
  const isStill = useLook(control.settings);
  const screen = useRef<HTMLDivElement>(null);
  const [isShort] = useState(() => !isFirstOpen());
  const [isOpened, setIsOpened] = useState(isReopened);
  const focusMain = useCallback(() => screen.current?.querySelector("main")?.focus(), []);
  useRescueFocus(state.kind === "failed", focusMain);
  const finishSplash = useCallback(() => {
    rememberOpened();
    setIsOpened(true);
  }, []);

  return (
    <SpeechContext value={speech}>
      <div className="screen" ref={screen} inert={!isOpened}>
        {state.kind === "ready" && <Ready start={state.start} control={control} focusMain={focusMain} />}
        {state.kind === "failed" && <StartFailed error={state.error} isRetrying={state.isRetrying} onRetry={retry} />}
        <div className="window-corner"><WindowControls /></div>
      </div>
      {!isOpened && <Splash behind={screen} isReady={state.kind !== "reading"} isShort={isShort} isStill={isStill} onDone={finishSplash} />}
    </SpeechContext>
  );
}

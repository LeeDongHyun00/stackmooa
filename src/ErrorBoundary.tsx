import { Component, type ReactNode } from "react";
import { WindowControls } from "./components/WindowControls.tsx";
import { guessLocale, SpeechContext, speechFor } from "./i18n/texts.ts";

/** 화면 코드가 고장 나도 빈 창을 보이지 않는다. 감시는 Rust가 하므로 화면만 다시 읽으면 된다. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { isBroken: boolean }> {
  override state = { isBroken: false };

  static getDerivedStateFromError(): { isBroken: boolean } {
    return { isBroken: true };
  }

  override render(): ReactNode {
    if (!this.state.isBroken) return this.props.children;
    // 고른 언어는 useLook이 문서에 적어 둔다. 그 전에 고장 났으면 컴퓨터의 언어를 쓴다.
    const speech = speechFor(guessLocale(document.documentElement.lang || navigator.language));
    return (
      <SpeechContext value={speech}>
        <main className="broken" role="alert" data-tauri-drag-region>
          <h1 className="title">{speech.t("error.internal")}</h1>
          <button type="button" className="button main" onClick={() => location.reload()}>{speech.t("action.retry")}</button>
        </main>
        <div className="window-corner"><WindowControls /></div>
      </SpeechContext>
    );
  }
}

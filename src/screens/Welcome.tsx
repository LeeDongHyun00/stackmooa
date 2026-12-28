import { type ReactNode, useRef } from "react";
import { Button } from "../components/Button.tsx";
import { Notice } from "../components/Notice.tsx";
import type { DemoControl } from "../features/demo/useDemo.ts";
import { useRescueFocus } from "../hooks/useRescueFocus.ts";
import { useSpeech } from "../i18n/texts.ts";
import { Frame } from "./Frame.tsx";

interface WelcomeProps {
  version: string;
  /** 앱 머리의 오른쪽 */
  tools: ReactNode;
  notices: ReactNode;
  demo: DemoControl;
  onConnect: () => void;
}

/** 연결한 서비스가 없을 때의 화면. 지켜보는 것이 없으므로 괜찮다고 말하지 않는다. 데모는 첫 그림이 와야 열리고, 열지 못하면 여기서 말한다. */
export function Welcome({ version, tools, notices, demo, onConnect }: WelcomeProps) {
  const { t, say } = useSpeech();
  const { isOpening, problem, start } = demo;
  const row = useRef<HTMLDivElement>(null);
  // 다시 시도하기를 누르면 그 버튼은 알림과 함께 사라진다. 같은 일을 하는 버튼으로 옮긴다.
  useRescueFocus(problem !== null, () => row.current?.querySelector<HTMLElement>("button:last-of-type")?.focus());
  return (
    <Frame
      tone="unknown" headline={t("welcome.headline")} detail={t("play.welcome")} aside={<div className="welcome-picture" aria-hidden="true" />}
      tools={tools} shore={t("settings.version", { version: { type: "text", value: version } })}
    >
      <div className="row" ref={row}>
        <Button look="main" onPress={onConnect}>{t("action.connect")}</Button>
        <Button isBusy={isOpening} onPress={start}>{t("action.try_demo")}</Button>
        <output className="small soft">{isOpening && t("play.opening")}</output>
      </div>
      <div className="notices" aria-live="polite">
        {problem && (
          <Notice tone="unknown" title={t("play.failed")} actions={problem.retryable && <Button onPress={start}>{t("action.retry")}</Button>}>
            <p>{say(problem.message)}</p>
          </Notice>
        )}
        {notices}
      </div>
    </Frame>
  );
}

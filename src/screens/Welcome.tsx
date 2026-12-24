import type { ReactNode } from "react";
import { Button } from "../components/Button.tsx";
import { useSpeech } from "../i18n/texts.ts";
import { Frame } from "./Frame.tsx";

interface WelcomeProps {
  version: string;
  /** 앱 머리의 오른쪽 */
  tools: ReactNode;
  notices: ReactNode;
  isDemoStarting: boolean;
  onTryDemo: () => void;
}

/** 연결한 서비스가 없을 때의 화면. 지켜보는 것이 없으므로 괜찮다고 말하지 않는다. */
export function Welcome({ version, tools, notices, isDemoStarting, onTryDemo }: WelcomeProps) {
  const { t } = useSpeech();
  return (
    <Frame
      tone="unknown" headline={t("welcome.headline")} detail={t("play.welcome")} aside={<div className="welcome-picture" aria-hidden="true" />}
      tools={tools} shore={t("settings.version", { version: { type: "text", value: version } })}
    >
      <div className="row"><Button look="main" isBusy={isDemoStarting} onPress={onTryDemo}>{t("action.try_demo")}</Button></div>
      <div className="notices" aria-live="polite">{notices}</div>
    </Frame>
  );
}

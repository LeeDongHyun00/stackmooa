import { Button } from "../components/Button.tsx";
import { Notice } from "../components/Notice.tsx";
import type { UpdateControl } from "../hooks/useUpdates.ts";
import { useSpeech } from "../i18n/texts.ts";

/** 받아 둔 새 판을 알리고 설치하게 한다. 저장된 자료를 열지 못했을 때도 새 판이 답일 수 있어 두 화면이 함께 쓴다. */
export function UpdateNotice({ updates }: { updates: UpdateControl }) {
  const { t, say } = useSpeech();
  const { ready, look, problem, isInstalling, install } = updates;
  if (ready !== null) {
    return (
      <Notice
        tone="ok" title={t("update.ready", { version: { type: "text", value: ready } })}
        actions={<Button look="main" isBusy={isInstalling} onPress={install}>{t("update.install")}</Button>}
      >
        <p>{problem ? say(problem) : t("update.on_quit")}</p>
      </Notice>
    );
  }
  // 설치하려는데 그사이 거둬들인 때. 누른 카드가 사라지므로 까닭을 남긴다.
  return look === "idle" && problem ? <Notice tone="info" title={say(problem)} /> : null;
}

import { type ReactNode, useCallback, useState } from "react";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { BlindSpots } from "./BlindSpots.tsx";
import { Page } from "./Page.tsx";

/** The one thing that has to be known before the map is trusted: it only watches while it is on. */
export function BeforePage({ tools, onGo }: { tools: ReactNode; onGo: () => void }) {
  const { t } = useSpeech();
  const [isListOpen, setIsListOpen] = useState(false);
  const close = useCallback(() => setIsListOpen(false), []);
  return (
    <>
      <Page
        headline={t("connect.before.title")} detail={t("connect.before.body")} tools={tools}
        actions={<><Button look="main" onPress={onGo}>{t("connect.before.go")}</Button><Button onPress={() => setIsListOpen(true)}>{t("connect.blind.open")}</Button></>}
      />
      {isListOpen && <BlindSpots onClose={close} />}
    </>
  );
}

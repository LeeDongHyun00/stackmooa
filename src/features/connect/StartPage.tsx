import { type ReactNode, useRef } from "react";
import type { Connection } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { Page } from "./Page.tsx";
import { isConnected, nameOf, PROVIDERS } from "./providers.ts";

interface StartPageProps {
  connections: readonly Connection[];
  isBusy: boolean;
  problem: ReactNode;
  tools: ReactNode;
  onGo: () => void;
  onLeave: () => void;
}

/** What it takes and what they get for it. A token that was saved before the app was closed counts. */
export function StartPage({ connections, isBusy, problem, tools, onGo, onLeave }: StartPageProps) {
  const { t } = useSpeech();
  const notice = useRef<HTMLDivElement>(null);
  useRescueFocus(Boolean(problem), () => notice.current?.closest("main")?.focus());
  const aside = (
    <ul className="connect-cards">
      {PROVIDERS.map((provider) => (
        <li key={provider}>
          <h2 className="title">{nameOf(provider)}</h2>
          <p>{t(`connect.start.${provider}`)}</p>
          {isConnected(connections, provider) && <b className="connect-done">✓ {t("connect.done")}</b>}
        </li>
      ))}
    </ul>
  );
  return (
    <Page
      headline={t("connect.start.title")} detail={t("connect.start.body")} aside={aside} tools={tools}
      actions={<><Button look="main" isBusy={isBusy} onPress={onGo}>{t("connect.start.go")}</Button><Button onPress={onLeave}>{t("action.later")}</Button></>}
    >
      <ul className="connect-facts">
        <li>{t("connect.start.token")}</li>
        <li>{t("connect.start.reads")}</li>
        <li>{t("connect.start.one")}</li>
      </ul>
      <div ref={notice} aria-live="polite">{problem}</div>
    </Page>
  );
}

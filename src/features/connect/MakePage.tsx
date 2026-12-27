import { type ReactNode, useState } from "react";
import { Button } from "../../components/Button.tsx";
import { Notice } from "../../components/Notice.tsx";
import { useCommand } from "../lead/useCommand.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { Page } from "./Page.tsx";
import { named, type Provider, TOKEN_PAGES } from "./providers.ts";
import { TokenPage } from "./TokenPage.tsx";

const STEPS: Record<Provider, readonly TextKey[]> = {
  vercel: ["connect.make.vercel.name", "connect.make.vercel.scope", "connect.make.vercel.expiration", "connect.make.vercel.create"],
  supabase: ["connect.make.supabase.name", "connect.make.supabase.projects", "connect.make.supabase.permissions", "connect.make.supabase.create"],
};

interface MakePageProps {
  provider: Provider;
  tools: ReactNode;
  onDone: () => void;
  onBack: () => void;
  /** Missing where only this provider will do */
  onSkip?: (() => void) | undefined;
}

/** How the token is made on the page of the provider. That it could do more than this app does is said here, before it exists. */
export function MakePage({ provider, tools, onDone, onBack, onSkip }: MakePageProps) {
  const { t } = useSpeech();
  const { error, isBusy, run } = useCommand();
  const [hasOpened, setHasOpened] = useState(false);
  const url = TOKEN_PAGES[provider];
  const open = (): void => {
    run(() => call("link_open", { url }));
    setHasOpened(true);
  };
  // What comes next is the main thing: first the page, then the token.
  const opening = <Button key="open" look={hasOpened ? "normal" : "main"} isBusy={isBusy} onPress={open}>{t("connect.make.open", named(provider))}</Button>;
  const done = <Button key="done" look={hasOpened ? "main" : "normal"} onPress={onDone}>{t("connect.make.done")}</Button>;
  return (
    <Page
      headline={t("connect.make.title", named(provider))} detail={t("connect.make.order")} aside={<TokenPage provider={provider} />} tools={tools}
      actions={<>{opening}{done}{onSkip && <Button onPress={onSkip}>{t("connect.make.skip", named(provider))}</Button>}<Button onPress={onBack}>{t("action.back")}</Button></>}
    >
      <ol className="connect-steps">{STEPS[provider].map((step) => <li key={step}>{t(step)}</li>)}</ol>
      {provider === "vercel" && <Notice tone="warning" title={t("connect.make.writes.title")}><p>{t("connect.make.writes.body")}</p></Notice>}
      <div aria-live="polite">
        {error && <Notice tone="unknown" title={t("connect.make.unopened")}><p className="connect-url">{t("connect.make.unopened_body", { url: { type: "text", value: url } })}</p></Notice>}
      </div>
    </Page>
  );
}

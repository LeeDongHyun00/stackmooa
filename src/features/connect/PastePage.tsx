import { type ReactNode, type SyntheticEvent, useId, useRef } from "react";
import type { AppError, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { Notice } from "../../components/Notice.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { Page } from "./Page.tsx";
import { problemOf, refusalOf } from "./problems.ts";
import { named, type Provider } from "./providers.ts";

interface PastePageProps {
  provider: Provider;
  /** An answer that says no */
  refused: ConnectionCheck | null;
  error: AppError | null;
  isBusy: boolean;
  tools: ReactNode;
  onCheck: (token: string) => void;
  onBack: () => void;
}

/** The token is never kept in the state of the window. It leaves the field in the moment it is sent. */
export function PastePage({ provider, refused, error, isBusy, tools, onCheck, onBack }: PastePageProps) {
  const speech = useSpeech();
  const { t } = speech;
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const submit = (event?: SyntheticEvent): void => {
    event?.preventDefault();
    if (!field.current || isBusy) return;
    const { value } = field.current;
    field.current.value = "";
    onCheck(value);
  };
  const problem = error ? problemOf(error, provider, false, speech) : refused && refusalOf(refused, speech);
  // A token that lacks something, or that is for another service, is no better the second time.
  const canTryAgain = error ? error.code !== "wrong_provider" : refused?.reason !== "missing_permission";
  return (
    <Page
      headline={t("connect.paste.title")} detail={t("connect.paste.hidden")} tools={tools} headlineId={`${id}-title`} field={field}
      aside={<ul className="connect-facts connect-promise"><li>{t("connect.paste.where", named(provider))}</li><li>{t("connect.start.reads")}</li><li>{t("connect.paste.remove")}</li></ul>}
      actions={<><Button look="main" isBusy={isBusy} onPress={submit}>{t("connect.paste.go")}</Button><Button onPress={onBack}>{t("action.back")}</Button></>}
    >
      <form className="connect-field" autoComplete="off" onSubmit={submit}>
        <label id={`${id}-label`} htmlFor={id}>{t("connect.paste.label", named(provider))}</label>
        <input ref={field} id={id} type="password" aria-labelledby={`${id}-title ${id}-label`} aria-describedby={`${id}-news`} autoComplete="off" spellCheck={false} readOnly={isBusy} />
      </form>
      <div id={`${id}-news`} aria-live="polite">
        {isBusy && <p className="small">{t("connect.paste.busy", named(provider))}</p>}
        {problem && <Notice tone="warning" title={problem.title}><p>{problem.body}</p>{canTryAgain && <p>{t("connect.problem.paste_again")}</p>}</Notice>}
      </div>
    </Page>
  );
}

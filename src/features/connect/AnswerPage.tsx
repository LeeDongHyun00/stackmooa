import { type ReactNode, useState } from "react";
import type { AppError, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { Notice } from "../../components/Notice.tsx";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import { Expiry, expiresAt, NOT_CHOSEN } from "./Expiry.tsx";
import { Page } from "./Page.tsx";
import { gapsOf } from "./permissions.ts";
import { problemOf } from "./problems.ts";
import { dayText, named } from "./providers.ts";

function Gaps({ names }: { names: readonly string[] }) {
  const { t } = useSpeech();
  return <ul className="connect-gaps">{gapsOf(names).map((gap) => <li key={gap.names.join()}><b lang="en">{gap.names.join(", ")}</b>{gap.without && <span>{t(gap.without)}</span>}</li>)}</ul>;
}

function projectsIn({ projects, allProjects }: ConnectionCheck, { t }: Speech): string {
  if (!projects.length) return t(allProjects ? "connect.answer.no_projects" : "connect.answer.projects_unread");
  const seen = t("connect.answer.projects", { n: { type: "count", value: projects.length } });
  return allProjects ? seen : `${seen} ${t("connect.answer.more_projects")}`;
}

interface AnswerPageProps {
  check: ConnectionCheck;
  error: AppError | null;
  isBusy: boolean;
  tools: ReactNode;
  onSave: (expiresAt: string | null) => void;
  onAgain: () => void;
}

/** What the token can do and what it can't. Missing and "could not be checked" are never the same. */
export function AnswerPage({ check, error, isBusy, tools, onSave, onAgain }: AnswerPageProps) {
  const speech = useSpeech();
  const { t, locale } = speech;
  const { provider, missingPermissions: missing, uncheckedPermissions: unchecked } = check;
  const [chosen, setChosen] = useState(NOT_CHOSEN);
  const [isMissing, setIsMissing] = useState(false);
  const save = (): void => {
    // Rust knows the day itself where the provider told it.
    const day = check.expiresAt ? null : expiresAt(chosen);
    setIsMissing(day === undefined);
    if (day !== undefined) onSave(day);
  };
  const problem = error && problemOf(error, provider, true, speech);
  const has = { missing: missing.length > 0, unchecked: unchecked.length > 0, tooMuch: provider === "supabase" && check.canWrite };
  // With a token that shows nothing, or that could change anything, a new one is the better next step.
  const isPoor = has.tooMuch || (check.allProjects && !check.projects.length);
  const aside = (has.missing || has.unchecked || has.tooMuch) && (
    <>
      {has.missing && <Notice tone="warning" title={t("connect.answer.missing.title")}><p>{t("connect.answer.missing.body")}</p><Gaps names={missing} /></Notice>}
      {has.unchecked && <Notice tone="unknown" title={t("connect.answer.unchecked.title")}><p>{t("connect.answer.unchecked.body")}</p><Gaps names={unchecked} /></Notice>}
      {has.tooMuch && <Notice tone="warning" title={t("connect.answer.writes.title")}><p>{t("connect.answer.writes.body")}</p></Notice>}
    </>
  );
  return (
    <Page
      headline={t("connect.answer.title", named(provider))} detail={projectsIn(check, speech)} aside={aside} tools={tools}
      actions={<><Button look={isPoor ? "normal" : "main"} isBusy={isBusy} onPress={save}>{t("connect.answer.go")}</Button><Button look={isPoor ? "main" : "normal"} onPress={() => { if (!isBusy) onAgain(); }}>{t("connect.answer.redo")}</Button></>}
    >
      {check.expiresAt
        ? <p>{t("connect.answer.ends", { day: { type: "text", value: dayText(check.expiresAt, locale) } })}</p>
        : <Expiry chosen={chosen} onChange={(next) => { setChosen(next); setIsMissing(false); }} isMissing={isMissing} />}
      <div aria-live="polite">{problem && <Notice tone="warning" title={problem.title}><p>{problem.body}</p></Notice>}</div>
    </Page>
  );
}

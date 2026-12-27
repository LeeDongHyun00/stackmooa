import type { ReactNode } from "react";
import { useSpeech } from "../../i18n/texts.ts";
import { PERMISSIONS } from "./permissions.ts";
import { named, type Provider } from "./providers.ts";

function Field({ number, label, children }: { number: number; label: string; children: ReactNode }) {
  return <div className="paper-field"><span className="paper-number" aria-hidden="true">{number}</span><span className="paper-label">{label}</span><div className="paper-value">{children}</div></div>;
}

function Names({ title, isOfOrganization }: { title: string; isOfOrganization: boolean }) {
  return (
    <section className="paper-names" data-stands-out={isOfOrganization}>
      <h3 className="small">{title}</h3>
      <ul>{PERMISSIONS.filter((one) => (one.isOfOrganization ?? false) === isOfOrganization).map(({ name }) => <li key={name} lang="en"><span>{name}</span><b>Read only</b></li>)}</ul>
    </section>
  );
}

/** Our own drawing of what has to be chosen, with the numbers of the steps. English words are the ones on the page of the provider. */
export function TokenPage({ provider }: { provider: Provider }) {
  const { t } = useSpeech();
  const isVercel = provider === "vercel";
  return (
    <section className="paper" aria-label={t("connect.page.label", named(provider))}>
      <p className="paper-host small soft" lang="en">{isVercel ? "vercel.com" : "supabase.com"}</p>
      <Field number={1} label={t("connect.page.name")}><span className="paper-box">StackMooa</span>{!isVercel && <><span className="paper-label">{t("connect.page.expiry")}</span><span className="paper-box">{t("connect.page.until_value")}</span></>}</Field>
      {isVercel
        ? <>
            <Field number={2} label="Scope"><span className="paper-box">{t("connect.page.team_value")}</span><span aria-hidden="true">›</span><span className="paper-box">{t("connect.page.project_value")}</span></Field>
            <Field number={3} label="Expiration"><span className="paper-box">{t("connect.page.until_value")}</span></Field>
            <Field number={4} label=""><span className="paper-press" lang="en">Create</span></Field>
          </>
        : <>
            <Field number={2} label={t("connect.page.project")}><span className="paper-box">{t("connect.page.project_value")}</span></Field>
            <Field number={3} label={t("connect.page.permissions")}><Names title={t("connect.page.organization")} isOfOrganization /><Names title={t("connect.page.rest")} isOfOrganization={false} /></Field>
            <Field number={4} label=""><span className="paper-press">{t("connect.page.create")}</span></Field>
          </>}
    </section>
  );
}

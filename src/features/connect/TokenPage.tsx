import type { ReactNode } from "react";
import { useSpeech } from "../../i18n/texts.ts";
import { GROUPS, PERMISSIONS } from "./permissions.ts";
import { named, type Provider } from "./providers.ts";

/** The labels are the words on the page of the provider, which is in English only. */
function Field({ number, label, children }: { number: number; label: string; children: ReactNode }) {
  return <div className="paper-field"><span className="paper-number" aria-hidden="true">{number}</span><span className="paper-label" lang="en">{label}</span><div className="paper-value">{children}</div></div>;
}

const Press = ({ children }: { children: string }) => <span className="paper-press" lang="en">{children}</span>;

function Permissions() {
  const { t } = useSpeech();
  const last = GROUPS.at(-1);
  return GROUPS.map((group) => (
    <section key={group} className="paper-names" data-stands-out={group === last}>
      <h2 className="small"><span lang="en">{group}</span>{group === last && ` · ${t("connect.page.last")}`}</h2>
      <ul lang="en">{PERMISSIONS.filter((one) => one.group === group).map(({ name }) => <li key={name}><span>{name}</span><b>Read only</b></li>)}</ul>
    </section>
  ));
}

function VercelPage() {
  const { t } = useSpeech();
  return (
    <>
      <Field number={1} label="Token Name"><span className="paper-box">StackMooa</span></Field>
      <Field number={2} label="Scope"><span className="paper-box">{t("connect.page.team_value")}</span><span aria-hidden="true">›</span><span className="paper-box">{t("connect.page.project_value")}</span></Field>
      <Field number={3} label="Expiration"><span className="paper-box">{t("connect.page.until_value")}</span></Field>
      <Field number={4} label=""><Press>Create Token</Press></Field>
    </>
  );
}

function SupabasePage() {
  const { t } = useSpeech();
  return (
    <>
      <Field number={1} label="Name"><span className="paper-box">StackMooa</span><span className="paper-label" lang="en">Expires in</span><span className="paper-box">{t("connect.page.days_value")}</span></Field>
      <Field number={2} label="Resource access"><span className="paper-box" lang="en">Organization</span><span aria-hidden="true">›</span><span className="paper-box">{t("connect.page.organization_value")}</span></Field>
      <Field number={3} label="Permissions"><span className="paper-label" lang="en">Preset</span><span className="paper-box" lang="en">No access</span><Permissions /></Field>
      <Field number={4} label=""><Press>Review access</Press><span className="small" lang="en">Read on <b>{PERMISSIONS.length}</b> capabilities, across 1 organization.</span></Field>
      <Field number={5} label=""><Press>Create token</Press></Field>
    </>
  );
}

/** Our own drawing of what has to be chosen, with the numbers of the steps */
export function TokenPage({ provider }: { provider: Provider }) {
  const { t } = useSpeech();
  return (
    <section className="paper" aria-label={t("connect.page.label", named(provider))}>
      <p className="paper-host small soft" lang="en">{provider === "vercel" ? "vercel.com" : "supabase.com"}</p>
      {provider === "vercel" ? <VercelPage /> : <SupabasePage />}
    </section>
  );
}

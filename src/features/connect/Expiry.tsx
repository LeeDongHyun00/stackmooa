import { useId } from "react";
import { Choice } from "../../components/Choice.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { dayAfter } from "./providers.ts";

const DAYS = ["7", "30", "90"] as const;
export type Kind = (typeof DAYS)[number] | "other" | "unknown";

export interface Chosen {
  kind: Kind | null;
  /** The day of "other", as the field writes it */
  date: string;
}

export const NOT_CHOSEN: Chosen = { kind: null, date: "" };

/** undefined: nothing chosen yet. null: the person doesn't know. */
export function expiresAt({ kind, date }: Chosen, now = Date.now()): string | null | undefined {
  if (kind === null) return undefined;
  if (kind === "unknown") return null;
  if (kind !== "other") return dayAfter(Number(kind), now);
  // It still works on its last day, as far as anybody knows.
  const end = new Date(`${date}T23:59:59`);
  return Number.isNaN(end.getTime()) || end.getTime() <= now ? undefined : end.toISOString();
}

/** Asked only where the provider doesn't tell. Nothing is chosen beforehand: a wrong day would warn at the wrong time. */
export function Expiry({ chosen, onChange, isMissing }: { chosen: Chosen; onChange: (chosen: Chosen) => void; isMissing: boolean }) {
  const { t, show } = useSpeech();
  const id = useId();
  return (
    <div className="connect-expiry">
      <Choice<Kind | ""> label={t("connect.expiry.ask")} value={chosen.kind ?? ""} onChange={(kind) => { if (kind) onChange({ ...chosen, kind }); }}
        options={[...DAYS.map((days) => ({ value: days, label: show({ type: "days", value: Number(days) }) })), { value: "other", label: t("connect.expiry.other") }, { value: "unknown", label: t("connect.expiry.unknown") }]}
      />
      {chosen.kind === "other" && (
        <div className="connect-field"><label htmlFor={id}>{t("connect.expiry.date")}</label><input id={id} type="date" value={chosen.date} onChange={(event) => onChange({ ...chosen, date: event.target.value })} /></div>
      )}
      <p className="small">{t(chosen.kind === "unknown" ? "connect.expiry.unknown_note" : "connect.expiry.known")}</p>
      <div aria-live="polite">{isMissing && <p className="connect-missing small">{t(chosen.kind === "other" ? "connect.expiry.past" : "connect.expiry.missing")}</p>}</div>
    </div>
  );
}

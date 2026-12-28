// What people did today, in rows (signs of life). Never "0 saved", and never a server's work as something people did.

import type { LifeAct, LifeKind, SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { ago } from "../node/stamp.ts";
import type { Row } from "../words/Rows.tsx";

const count = (value: number): MessageParam => ({ type: "count", value });
const sentences = (...parts: (string | null)[]): string => parts.filter(Boolean).join(". ");

/** What is said about one kind */
type Act = Pick<LifeAct, "count" | "lastAt" | "isLastKnown">;

/** Accounts that somebody made by hand, with the key of the server */
const byAdmin = ({ kind, name }: LifeAct): boolean => kind === "new_account" && name === "by_admin";

/** Several names of one kind, such as two ways to sign in, as one */
function joined(acts: LifeAct[], someMissing: boolean): Act | null {
  if (acts.length === 0) return null;
  const newest = acts.reduce((one, other) => (Date.parse(other.lastAt) > Date.parse(one.lastAt) ? other : one));
  // One count that nobody knows makes the sum unknown.
  const sum = acts.reduce<number | null>((all, one) => (all === null || one.count === null ? null : all + one.count), 0);
  // A name that is missing in the list may have more, and later ones.
  return { count: someMissing ? null : sum, lastAt: newest.lastAt, isLastKnown: !someMissing && acts.every((one) => one.isLastKnown) };
}

function lastWords({ dayStart }: SignsOfLife, asOf: string, { lastAt, isLastKnown }: Act, { t, show }: Speech): string {
  const duration = Date.parse(lastAt) >= Date.parse(dayStart) ? null : ago(Date.parse(lastAt), asOf);
  const when = duration ? t("life.ago", { duration }) : show({ type: "time", value: lastAt });
  return t(isLastKnown ? "life.last" : "life.last_seen", { when: { type: "text", value: when } });
}

function todayWords({ isWhole }: SignsOfLife, act: Act, { t }: Speech): string {
  if (act.count === null || (act.count === 0 && !isWhole)) return t("life.count_unknown");
  if (act.count === 0) return t("life.none_today");
  return t(isWhole ? "life.today" : "life.so_far", { count: count(act.count) });
}

const wordsOf = (life: SignsOfLife, asOf: string, act: Act, speech: Speech): string => sentences(todayWords(life, act, speech), lastWords(life, asOf, act, speech));

/** Without a save by a person or a visitor: what can be said instead */
function withoutSaves({ saves, acts }: SignsOfLife, { t, show }: Speech): string {
  switch (saves.kind) {
    // What a server saved was seen, too. That is no table that people saved into.
    case "seen": return t(acts.some((one) => one.kind === "saved" && (one.count ?? 0) > 0 && !one.isByServer) ? "life.other_tables" : "life.by_server");
    case "only_changes": return sentences(t("life.only_changes"), saves.callsFunctions ? t("life.by_functions") : null);
    case "only_functions": return t("life.only_functions");
    case "written_elsewhere": return t("life.written_elsewhere", { when: { type: "text", value: show({ type: "time", value: saves.lastAt }) } });
    case "none_seen": return t("life.none_seen");
    case "unknown": return t("life.unknown", { reason: { type: "text", value: t(`reason.${saves.reason}`) } });
  }
}

function savedRow(life: SignsOfLife, asOf: string, speech: Speech): Row {
  const { t } = speech;
  const act = life.acts.find((one) => one.kind === "saved" && one.name === life.table?.name);
  if (!act) return { name: t("life.saved"), text: withoutSaves(life, speech) };
  const name = t("life.saved_in", { table: { type: "text", value: act.name } });
  if (act.isByServer) return { name, text: t("life.by_server") };
  // What is known of the day is worth more than when it was last.
  if (act.count === 0 && life.saves.kind !== "seen") return { name, text: sentences(withoutSaves(life, speech), lastWords(life, asOf, act, speech)) };
  return { name, text: wordsOf(life, asOf, act, speech) };
}

const OTHERS: [LifeKind, TextKey][] = [["sign_in", "life.sign_in"], ["new_account", "life.new_account"], ["upload", "life.upload"]];

/** A kind that was never seen has no row. Two rows are a whole answer. */
export function lifeRows(life: SignsOfLife, asOf: string, speech: Speech): Row[] {
  const others = OTHERS.flatMap(([kind, name]): Row[] => {
    const act = joined(life.acts.filter((one) => one.kind === kind && !one.isByServer && !byAdmin(one)), life.someMissing);
    return act ? [{ name: speech.t(name), text: wordsOf(life, asOf, act, speech) }] : [];
  });
  return [savedRow(life, asOf, speech), ...others];
}

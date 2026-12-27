import type { AppError, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import type { Speech } from "../../i18n/texts.ts";
import { named, type Provider } from "./providers.ts";

export interface Told {
  title: string;
  body: string;
}

/** What the provider said about a token it doesn't take. Wrong, run out and deleted look the same to it, so they are said together. */
export function refusalOf({ provider, reason, missingPermissions }: ConnectionCheck, { t }: Speech): Told {
  if (reason === "missing_permission") {
    return { title: t("connect.problem.no_projects_permission"), body: t("connect.problem.permissions", { names: { type: "text", value: missingPermissions.join(", ") } }) };
  }
  if (reason === "token_expired") return { title: t("connect.problem.run_out"), body: t("connect.problem.run_out_body") };
  return { title: t("connect.problem.refused", named(provider)), body: t("connect.problem.refused_body") };
}

/** Why nothing is known about the token, or why it was not saved. None of these blames the token for something else. */
export function problemOf(error: AppError, provider: Provider, isSaving: boolean, { t, say }: Speech): Told {
  const { code, message, reason } = error;
  if (code === "secret_store_unavailable") return { title: t("connect.problem.vault"), body: t("connect.problem.vault_body") };
  const unknown = isSaving ? t("connect.problem.not_saved") : t("connect.problem.not_the_token");
  if (code === "read_failed" && !isSaving) {
    // Without a reason nobody has found out whether there is internet at all, so the provider isn't blamed either.
    return { title: t(reason === null ? "connect.problem.nobody_knows" : "connect.problem.no_answer", named(provider)), body: unknown };
  }
  if (!isSaving && code === "wrong_provider") return { title: say(message), body: t("connect.problem.other_token", named(provider)) };
  if (!isSaving && code === "rate_limited") return { title: say(message), body: t("connect.problem.too_many") };
  if (!isSaving && code === "invalid_input") return { title: say(message), body: t("connect.problem.nothing_sent") };
  return { title: say(message), body: unknown };
}

import type { Connection, ConnectionCheck } from "../../../docs/stage1/contracts/ipc.ts";
import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";

export type Provider = ConnectionCheck["provider"];

/** The shorter way first */
export const PROVIDERS = ["vercel", "supabase"] as const satisfies readonly Provider[];
/** Names, not words: they are the same in every language. */
const NAMES: Record<Provider, string> = { vercel: "Vercel", supabase: "Supabase" };
/** Rust opens exactly these two pages, see link.rs. */
export const TOKEN_PAGES: Record<Provider, string> = { vercel: "https://vercel.com/account/settings/tokens", supabase: "https://supabase.com/dashboard/account/tokens" };

export const nameOf = (provider: Provider): string => NAMES[provider];
/** The value for `{provider}` in a text */
export const named = (provider: Provider): Record<string, MessageParam> => ({ provider: { type: "text", value: NAMES[provider] } });

/** A token that has run out or was refused doesn't count: a new one is needed. */
export const isConnected = (connections: readonly Connection[], provider: Provider): boolean => connections.some((one) => one.provider === provider && one.status === "ok");

const DAY_MS = 86_400_000;
export const dayAfter = (days: number, now = Date.now()): string => new Date(now + days * DAY_MS).toISOString();

export const dayText = (iso: string, locale: Locale): string =>
  new Intl.DateTimeFormat(locale === "ko" ? "ko-KR" : "en-US", { year: "numeric", month: "long", day: "numeric" }).format(new Date(iso));

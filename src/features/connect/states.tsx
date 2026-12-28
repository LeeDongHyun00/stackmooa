// Every page of the way with made-up answers, for the preview and the tests. The app never reads this file.
//   /preview.html?connect=answer-missing&locale=en&theme=dark&bar=off

import type { ReactNode } from "react";
import type { AppError, Connection, ConnectionCheck, ProjectChoice, ServiceCandidates } from "../../../docs/stage1/contracts/ipc.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { AnswerPage } from "./AnswerPage.tsx";
import { BeforePage } from "./BeforePage.tsx";
import { MakePage } from "./MakePage.tsx";
import { PastePage } from "./PastePage.tsx";
import { PERMISSIONS } from "./permissions.ts";
import { PickPage } from "./PickPage.tsx";
import type { Provider } from "./providers.ts";
import { StartPage } from "./StartPage.tsx";
import { type PartState, WayContext } from "./Way.tsx";

const nothing = (): void => undefined;
const nothingToRenew = (): null => null;
const failed = (code: AppError["code"], key: string): AppError => ({ code, message: { key }, retryable: true, reason: null });
const project = (choiceId: string, name: string, region: string | null = null, paused = false): ProjectChoice => ({ choiceId, name, region, paused });

export const SITE = project("v1", "my-shop-web");
export const BASE = project("s1", "my-shop", "ap-northeast-2");

export const CHECK: ConnectionCheck = {
  checkId: "c1", provider: "supabase", ok: true, reason: null, missingPermissions: [], uncheckedPermissions: [], canWrite: false,
  projects: [BASE], allProjects: true, expiresAt: null,
};
export const REFUSED: ConnectionCheck = { ...CHECK, checkId: null, ok: false, reason: "token_invalid", projects: [], allProjects: false };
export const CONNECTION: Connection = { id: "k1", provider: "vercel", status: "ok", projectCount: 1, createdAt: "2026-12-01T00:00:00Z", expiresAt: null, expirySource: "unknown" };
export const PAIR: ServiceCandidates = { vercel: [SITE], supabase: [BASE], incomplete: [], suggestion: { vercel: "v1", supabase: "s1", why: "similar_name" } };
const MANY: ServiceCandidates = { ...PAIR, vercel: [SITE, project("v2", "blog"), project("v3", "landing-page")], supabase: [BASE, project("s2", "blog-db", "eu-west-1", true)], suggestion: null };

type Tools = { tools: ReactNode };

const start = (connections: Connection[]) => (rest: Tools) => <StartPage connections={connections} isBusy={false} problem={null} onGo={nothing} onLeave={nothing} {...rest} />;
const make = (provider: Provider) => (rest: Tools) => <MakePage provider={provider} onDone={nothing} onBack={nothing} onSkip={nothing} {...rest} />;
const paste = (change: Partial<Parameters<typeof PastePage>[0]> = {}) => (rest: Tools) => <PastePage provider="supabase" refused={null} error={null} isBusy={false} onCheck={nothing} onBack={nothing} {...change} {...rest} />;
const answer = (change: Partial<ConnectionCheck> = {}, error: AppError | null = null) => (rest: Tools) => <AnswerPage check={{ ...CHECK, ...change }} error={error} isBusy={false} onSave={nothing} onAgain={nothing} {...rest} />;
const pick = (candidates: ServiceCandidates) => (rest: Tools) => <PickPage candidates={candidates} connected={["vercel", "supabase"]} error={null} isBusy={false} renew={nothingToRenew} onPick={nothing} onAgain={nothing} onBack={nothing} {...rest} />;

const PAGES: Record<string, (rest: Tools) => ReactNode> = {
  "start": start([]),
  "start-half": start([CONNECTION]),
  "make-vercel": make("vercel"),
  "make-supabase": make("supabase"),
  "paste": paste(),
  "paste-busy": paste({ isBusy: true }),
  "paste-refused": paste({ refused: REFUSED }),
  "paste-no-list": paste({ refused: { ...REFUSED, reason: "missing_permission", missingPermissions: ["Projects"] } }),
  "paste-offline": paste({ error: failed("network_down", "error.network_down") }),
  "paste-no-answer": paste({ error: { ...failed("read_failed", "connect.no_answer"), reason: "timeout" } }),
  "paste-nobody-knows": paste({ error: failed("read_failed", "connect.no_answer") }),
  "paste-limit": paste({ error: failed("rate_limited", "error.rate_limited") }),
  "paste-other": paste({ error: failed("wrong_provider", "error.wrong_provider") }),
  "paste-secret": paste({ error: failed("invalid_input", "error.key_service_role") }),
  "paste-late": paste({ error: failed("expired", "error.expired") }),
  "answer": answer(),
  "answer-vercel": answer({ provider: "vercel", canWrite: true, projects: [SITE], expiresAt: "2027-03-27T00:00:00Z" }),
  "answer-missing": answer({ missingPermissions: ["Organizations", "Organization settings", "Backups"] }),
  "answer-mixed": answer({ missingPermissions: ["Logs"], uncheckedPermissions: ["Usage analytics", "Disk config"] }),
  "answer-empty": answer({ projects: [], uncheckedPermissions: PERMISSIONS.filter((one) => one.name !== "Projects").map((one) => one.name) }),
  "answer-legacy": answer({ canWrite: true }),
  "answer-vault": answer({}, failed("secret_store_unavailable", "error.secret_store_unavailable")),
  "pick": pick(PAIR),
  "pick-many": pick(MANY),
  "pick-one-side": pick({ ...PAIR, vercel: [], incomplete: ["vercel"], suggestion: null }),
  "pick-none": pick({ vercel: [], supabase: [], incomplete: [], suggestion: null }),
  "before": (rest) => <BeforePage onGo={nothing} {...rest} />,
};

const WAYS: Record<string, [PartState, PartState, PartState]> = { start: ["next", "next", "next"], pick: ["done", "done", "now"], before: ["done", "done", "done"] };

/** The page for somebody who is here for the first time, with how far they are */
function OnTheWay({ state, children }: { state: string; children: ReactNode }) {
  const { t } = useSpeech();
  const page = state.split("-")[0]!;
  const token: [PartState, PartState, PartState] = state.endsWith("-vercel") ? ["now", "next", "next"] : ["done", "now", "next"];
  const [vercel, supabase, project] = state === "start-half" ? ["done", "next", "next"] as const : state === "answer-empty" ? ["skipped", "now", "next"] as const : WAYS[page] ?? token;
  const all = [{ name: "Vercel", state: vercel }, { name: "Supabase", state: supabase }, { name: t("connect.way.project"), state: project }];
  // Whoever swaps a token has only that to do.
  const parts = state === "answer-vault" ? [all[1]!] : all;
  return <WayContext value={{ parts, thirds: page === "paste" ? 1 : page === "answer" ? 2 : 0 }}>{children}</WayContext>;
}

export const STATES: Record<string, (rest: Tools) => ReactNode> = Object.fromEntries(
  Object.entries(PAGES).map(([state, page]) => [state, (rest: Tools) => <OnTheWay state={state}>{page(rest)}</OnTheWay>]),
);

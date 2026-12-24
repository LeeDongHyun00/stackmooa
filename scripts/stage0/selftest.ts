// 실측 스크립트 자체 시험: 진짜 계정 없이, 내 PC에 띄운 가짜 API로 probe-supabase·probe-vercel을 돌려
// (1) 끝까지 실행되는지, (2) 가짜 개인정보·토큰이 샘플 파일과 화면 출력에 하나도 남지 않는지 확인한다.
// 실행: node scripts/stage0/selftest.ts      (네트워크 밖으로 요청을 보내지 않는다)
// 결과 샘플을 눈으로 보고 싶으면 STAGE0_SELFTEST_KEEP=1 을 붙인다(임시 폴더에 남는다).

import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { spawn } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import type { AddressInfo } from "node:net";

const HERE = dirname(fileURLToPath(import.meta.url));

// 가짜 값들. 이 값이 결과물 어디에든 남으면 시험 실패다.
// 토큰·접속 문자열 모양의 가짜 값은 실행할 때 이어 붙여 만든다. 소스에 통째로 두면 비밀 검사 도구가 진짜 키로 오인할 수 있다.
const joinParts = (...parts: string[]): string => parts.join("");
const FAKE = {
  supabaseToken: joinParts("sbp", "_fc_selftest_0123456789abcdefghijklmnop"),
  vercelToken: joinParts("vcp", "_selftest0123456789abcdefghijklmnop"),
  ref: "abcdefghijklmnopqrst",
  orgSlug: "fakeorgslug",
  orgName: "Jane Doe Org",
  projectName: "My Secret Shop",
  email: "jane@example.com",
  ip: "203.0.113.5",
  ipv6: "2001:db8:85a3::8a2e:370:7334",
  userId: "usr_fake123",
  username: "janedoe",
  userName: "Jane Doe",
  teamId: "team_fake123",
  teamSlug: "janedoe-projects",
  vercelProjectId: "prj_fake123",
  vercelProjectName: "secret-shop",
  domain: "shop.janedoe.dev",
  functionSlug: "stripe-webhook",
  buildSecret: joinParts("postgres", "://user:pass", "@db.internal/app"),
  commitMessage: joinParts("rotate sk", "_live_51Hfake"),
  queryToken: "qtok_should_be_hidden",
  tableName: "customer_ledger",
  deployHook: "https://api.vercel.com/v1/integrations/deploy/hooktest",
  bypassKey: "bypass0123456789",
  envKey: "PAYMENT_PROVIDER_KEY",
  branch: "feature/secret-launch",
  repoId: 987654321,
  deploymentHash: "-9zq8-",
};

const LEAK_CHECKS: string[] = [
  FAKE.supabaseToken, FAKE.vercelToken, FAKE.ref, FAKE.orgSlug, FAKE.orgName, FAKE.projectName, FAKE.email, FAKE.ip,
  FAKE.ipv6, FAKE.userId, FAKE.username, FAKE.userName, FAKE.teamId, FAKE.teamSlug, FAKE.vercelProjectId,
  FAKE.vercelProjectName, FAKE.domain, FAKE.functionSlug, FAKE.buildSecret, FAKE.commitMessage, FAKE.queryToken,
  FAKE.tableName, FAKE.deployHook, FAKE.bypassKey, FAKE.envKey, FAKE.branch, String(FAKE.repoId), FAKE.deploymentHash,
];

function json(res: ServerResponse, body: unknown, status = 200): void {
  res.writeHead(status, { "Content-Type": "application/json", "X-RateLimit-Limit": "120", "X-RateLimit-Remaining": "119", "X-RateLimit-Reset": "60" });
  res.end(JSON.stringify(body));
}

function supabaseLogs(sql: string): unknown[] {
  if (sql.includes("mapKeys")) return [{ src: "edge_logs", attribute_keys: "request.headers.x_real_ip,request.method,request.path,response.status_code" }];
  if (sql.includes("as src, count()")) return [{ src: "edge_logs", n: 120 }, { src: "postgres_logs", n: 30 }, { src: "auth_logs", n: 12 }];
  if (sql.includes("unique constraint")) return [{ constraint_name: `${FAKE.tableName}_idempotency_key_key`, n: 4 }];
  if (sql.includes("as sqlstate")) return [{ sqlstate: "23505", severity: "ERROR", n: 4 }];
  if (sql.includes("path_prefix")) return [{ method: "POST", path_prefix: "/rest/v1", n: 20, sample_url: `/rest/v1/orders?token=${FAKE.queryToken}` }];
  if (sql.includes("'edge_logs'")) return [{ status: 200, n: 100, avg_origin_ms: 35.2, p95_origin_ms: 120 }];
  if (sql.includes("'auth_logs'")) return [{ path: "/token", status: "400", action: "login", n: 3, "auth_event.actor_username": FAKE.email, "request.headers.x_real_ip": FAKE.ip, user_agent: "Mozilla/5.0 test" }];
  if (sql.includes("'function_edge_logs'")) return [{ status: 500, n: 2, p95_execution_ms: 830 }];
  return [];
}

const METRICS = [
  "# HELP node_cpu_seconds_total Seconds the CPUs spent in each mode.",
  "# TYPE node_cpu_seconds_total counter",
  `node_cpu_seconds_total{service_type="db",supabase_project_ref="${FAKE.ref}",cpu="0",mode="idle"} 12345.6`,
  "# HELP node_memory_MemAvailable_bytes Memory information field MemAvailable_bytes.",
  "# TYPE node_memory_MemAvailable_bytes gauge",
  `node_memory_MemAvailable_bytes{supabase_project_ref="${FAKE.ref}"} 5.1e+08`,
  "# HELP node_filesystem_avail_bytes Filesystem space available to non-root users in bytes.",
  "# TYPE node_filesystem_avail_bytes gauge",
  `node_filesystem_avail_bytes{supabase_project_ref="${FAKE.ref}",mountpoint="/data"} 1.2e+09`,
].join("\n");

const project = {
  id: FAKE.ref, ref: FAKE.ref, organization_id: FAKE.orgSlug, organization_slug: FAKE.orgSlug, name: FAKE.projectName,
  region: "ap-northeast-2", created_at: "2026-01-01T00:00:00Z", status: "ACTIVE_HEALTHY",
  database: { host: `db.${FAKE.ref}.supabase.co`, version: "17.4.1", postgres_engine: "17", release_channel: "ga" },
};

function handleSupabase(path: string, url: URL, res: ServerResponse): void {
  const p = path.replace(`/v1/projects/${FAKE.ref}`, "/P");
  if (path === "/v1/projects") return json(res, [project]);
  if (path === "/v1/organizations") return json(res, [{ id: FAKE.orgSlug, slug: FAKE.orgSlug, name: FAKE.orgName }]);
  if (path === `/v1/organizations/${FAKE.orgSlug}`) return json(res, { id: FAKE.orgSlug, name: FAKE.orgName, plan: "free" });
  if (p === "/P") return json(res, project);
  if (p === "/P/health") return json(res, [{ name: "auth", healthy: true, status: "ACTIVE_HEALTHY", info: { name: "GoTrue", version: "2.170.0" } }]);
  if (p.startsWith("/P/analytics/endpoints/usage.")) return json(res, { result: [{ count: 12, timestamp: "2026-12-20T00:00:00Z", total_rest_requests: 10 }], error: null });
  if (p === "/P/advisors/security" || p === "/P/advisors/performance") {
    return json(res, { lints: [{ name: "rls_disabled_in_public", level: "ERROR", facing: "EXTERNAL", categories: ["SECURITY"], title: "RLS Disabled in Public", detail: `Table \`public.${FAKE.tableName}\` is public, but RLS has not been enabled.`, metadata: { schema: "public", name: FAKE.tableName, type: "table" }, cache_key: `rls_disabled_in_public_public_${FAKE.tableName}` }] });
  }
  if (p === "/P/analytics/endpoints/logs") return json(res, { result: supabaseLogs(url.searchParams.get("sql") ?? ""), error: null });
  if (p === "/P/analytics/metrics") { res.writeHead(200, { "Content-Type": "text/plain" }); res.end(METRICS); return; }
  if (p === "/P/config/disk/util") return json(res, { timestamp: "2026-12-21T00:00:00Z", metrics: { fs_size_bytes: 2147483648, fs_used_bytes: 400000000, fs_avail_bytes: 1747483648 } });
  if (p === "/P/readonly") return json(res, { enabled: false, override_enabled: false, override_active_until: "" });
  if (path.startsWith(`/v2/organizations/${FAKE.orgSlug}/usage/meters/`)) return json(res, { meter: "database_size", values: [{ project_ref: FAKE.ref, value: 400000000 }] });
  if (p === "/P/database/backups") return json(res, { region: "ap-northeast-2", walg_enabled: false, pitr_enabled: false, backups: [] });
  if (p === "/P/functions") return json(res, [{ id: "fn-0001", slug: FAKE.functionSlug, name: FAKE.functionSlug, status: "ACTIVE", version: 3, created_at: 1734000000000, updated_at: 1734567890000, verify_jwt: true }]);
  if (p === "/P/analytics/endpoints/functions.combined-stats") return json(res, { result: [{ timestamp: "2026-12-20T00:00:00Z", requests_count: 5, avg_execution_time: 120 }], error: null });
  return json(res, { message: "not found in mock" }, 404);
}

function handleVercel(path: string, res: ServerResponse): void {
  const deployment = {
    uid: "dpl_fake1", name: FAKE.vercelProjectName, url: `${FAKE.vercelProjectName}-abc123-${FAKE.teamSlug}.vercel.app`,
    state: "READY", readyState: "READY", target: "production", created: 1734567890000,
    creator: { uid: FAKE.userId, email: FAKE.email, username: FAKE.username },
    meta: { githubCommitAuthorName: FAKE.userName, githubCommitMessage: FAKE.commitMessage, githubCommitOrg: FAKE.username, githubCommitRepo: FAKE.vercelProjectName, githubCommitRef: FAKE.branch },
  };
  if (path === "/v2/user") return json(res, { user: { id: FAKE.userId, email: FAKE.email, name: FAKE.userName, username: FAKE.username, defaultTeamId: FAKE.teamId } });
  if (path === "/v2/teams") return json(res, { teams: [{ id: FAKE.teamId, slug: FAKE.teamSlug, name: `${FAKE.userName}'s projects`, billing: { plan: "hobby" } }] });
  if (path === `/v9/projects/${FAKE.vercelProjectId}`) return json(res, { id: FAKE.vercelProjectId, name: FAKE.vercelProjectName, protectionBypass: { [FAKE.bypassKey]: { scope: "automation-bypass" } } });
  if (path === "/v10/projects") return json(res, { projects: [{ id: FAKE.vercelProjectId, name: FAKE.vercelProjectName, accountId: FAKE.teamId, link: { type: "github", org: FAKE.username, repo: FAKE.vercelProjectName, repoId: FAKE.repoId, deployHooks: [{ name: "h", url: FAKE.deployHook }] }, env: [{ key: FAKE.envKey, value: "x" }], targets: { production: { id: "dpl_fake1", readySubstate: "PROMOTED", url: `${FAKE.vercelProjectName}-9zq8-${FAKE.teamSlug}.vercel.app` } }, latestDeployments: [{ plan: "hobby", alias: [`${FAKE.vercelProjectName}-git-${FAKE.branch}.vercel.app`] }], protectionBypass: { [FAKE.bypassKey]: { scope: "automation-bypass" } } }] });
  if (path === `/v9/projects/${FAKE.vercelProjectId}/domains`) return json(res, { domains: [{ name: FAKE.domain, apexName: "janedoe.dev", verified: true }] });
  if (path === "/v7/deployments") return json(res, { deployments: [deployment] });
  if (path === "/v3/deployments/dpl_fake1/events") return json(res, [{ type: "stdout", created: 1, text: `DATABASE_URL=${FAKE.buildSecret}` }, { type: "stderr", created: 2, text: `contact ${FAKE.email}`, level: "error" }]);
  if (path === "/v1/billing/charges") { res.writeHead(200, { "Content-Type": "application/jsonl" }); res.end(`${JSON.stringify({ BilledCost: 0, ServiceName: "Functions", ResourceName: FAKE.vercelProjectName })}\n`); return; }
  return json(res, { error: { code: "not_found" } }, 404);
}

function handleRuntimeLogs(res: ServerResponse): void {
  res.writeHead(200, { "Content-Type": "application/stream+json" });
  const line = { level: "error", message: `payment failed for ${FAKE.email} from ${FAKE.ip}`, source: "serverless", responseStatusCode: 500, requestMethod: "POST", requestPath: `/api/pay?token=${FAKE.queryToken}`, timestampInMs: 1734567890000, domain: FAKE.domain };
  res.write(`${JSON.stringify(line)}\n`);
  setTimeout(() => { res.write(`${JSON.stringify({ ...line, level: "info", responseStatusCode: 200 })}\n`); }, 300);
  setTimeout(() => res.end(), 1500);
}

function startMock(): Promise<{ base: string; close: () => void }> {
  const server = createServer((req: IncomingMessage, res: ServerResponse) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");
    const path = url.pathname;
    if (req.method !== "GET") return json(res, { message: "selftest: GET만 허용" }, 405);
    if (path === "/trigger") return json(res, { ok: true });
    if (path.startsWith("/sb")) return handleSupabase(path.slice(3), url, res);
    if (path.startsWith("/vc")) {
      const vpath = path.slice(3);
      if (vpath.endsWith("/runtime-logs")) return handleRuntimeLogs(res);
      return handleVercel(vpath, res);
    }
    return json(res, { message: "unknown" }, 404);
  });
  return new Promise((resolveStart) => {
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address() as AddressInfo;
      resolveStart({ base: `http://127.0.0.1:${port}`, close: () => server.close() });
    });
  });
}

function run(script: string, env: Record<string, string>): Promise<{ code: number | null; output: string }> {
  return new Promise((resolveRun) => {
    const child = spawn(process.execPath, [join(HERE, script)], { env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
    let output = "";
    child.stdout.on("data", (chunk: Buffer) => { output += chunk.toString("utf8"); });
    child.stderr.on("data", (chunk: Buffer) => { output += chunk.toString("utf8"); });
    child.on("close", (code) => resolveRun({ code, output }));
  });
}

function filesUnder(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    return statSync(full).isDirectory() ? filesUnder(full) : [full];
  });
}

async function main(): Promise<void> {
  const mock = await startMock();
  const outDir = mkdtempSync(join(tmpdir(), "stage0-selftest-"));
  const common = {
    STAGE0_SAMPLE_DIR: outDir,
    // .env.local의 실제 값이 섞이지 않도록 빈 값으로 덮는다(빈 값은 '없음'으로 취급된다)
    SUPABASE_PROJECT_REF: "", VERCEL_TEAM_ID: "", VERCEL_PROJECT: "", SITE_URL: "",
  };
  const failures: string[] = [];
  try {
    const sb = await run("probe-supabase.ts", { ...common, SUPABASE_ACCESS_TOKEN: FAKE.supabaseToken, STAGE0_SUPABASE_API_BASE: `${mock.base}/sb` });
    const vc = await run("probe-vercel.ts", {
      ...common, VERCEL_TOKEN: FAKE.vercelToken, STAGE0_VERCEL_API_BASE: `${mock.base}/vc`,
      STAGE0_RUNTIME_LOG_MS: "3000", VERCEL_LOG_TRIGGER_URL: `${mock.base}/trigger`,
    });
    if (sb.code !== 0) failures.push(`probe-supabase 종료 코드 ${sb.code}`);
    if (vc.code !== 0) failures.push(`probe-vercel 종료 코드 ${vc.code}`);

    const files = filesUnder(outDir);
    const expected = ["supabase/_summary.json", "supabase/sb-3-advisors-security.json", "supabase/db-7-metrics-families.json", "supabase/sb-5-auth.json",
      "vercel/_summary.json", "vercel/op-1-build-events.json", "vercel/ap-4-runtime-logs.json", "vercel/ap-4-runtime-logs-summary.json"];
    for (const rel of expected) if (!existsSync(join(outDir, rel))) failures.push(`샘플 파일이 없다: ${rel}`);

    const corpus: Array<[string, string]> = [["probe-supabase 출력", sb.output], ["probe-vercel 출력", vc.output], ...files.map((f): [string, string] => [f.slice(outDir.length + 1), readFileSync(f, "utf8")])];
    for (const [where, text] of corpus) {
      for (const secret of LEAK_CHECKS) if (text.includes(secret)) failures.push(`가짜 비밀 값이 남았다: ${where} ← "${secret.slice(0, 6)}…"`);
    }
    const summary = JSON.parse(readFileSync(join(outDir, "supabase", "_summary.json"), "utf8")) as { results: Array<{ ok: boolean; status: unknown; label: string }> };
    const bad = summary.results.filter((r) => !r.ok && r.status !== "skipped");
    for (const r of bad) failures.push(`supabase 호출 실패로 기록됨: ${r.label}`);
    if (!readFileSync(join(outDir, "supabase", "db-7-metrics-families.json"), "utf8").includes("node_cpu_seconds_total")) failures.push("지표 이름 목록이 비어 있다");

    console.log(`가짜 API로 실행: supabase 결과 ${summary.results.length}개, 샘플 파일 ${files.length}개, 누출 검사 값 ${LEAK_CHECKS.length}종`);
  } finally {
    mock.close();
    if (process.env.STAGE0_SELFTEST_KEEP === "1") console.log(`결과 폴더를 남겼다: ${outDir}`);
    else rmSync(outDir, { recursive: true, force: true });
  }
  if (failures.length > 0) {
    console.log(`\n자체 시험 실패 (${failures.length}건)\n- ${failures.join("\n- ")}`);
    process.exitCode = 1;
  } else {
    console.log("\n자체 시험 통과: 두 스크립트가 끝까지 돌았고, 가짜 토큰·개인정보가 출력과 샘플에 남지 않았다.");
  }
}

main().catch((error: unknown) => {
  console.error(`자체 시험 실행 실패: ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});

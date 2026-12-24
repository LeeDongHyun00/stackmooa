// Vercel REST API 실측: C-5, H-2a, AP-4, OP-1, 12장(토큰 범위·Hobby 로그·사용량·요청 한도)
// 실행: node scripts/stage0/probe-vercel.ts
//
// 필요한 값(.env.local 또는 환경 변수, 값은 출력하지 않는다)
//   VERCEL_TOKEN       Vercel 액세스 토큰. 읽기 전용 범위가 없으므로 가장 좁은 범위(가능하면 Project)와 짧은 만료로 만든다
//   VERCEL_TEAM_ID     (선택) 팀 ID. 없으면 계정 기본 팀을 자동으로 시도한다
//   VERCEL_PROJECT     (선택) 실측할 프로젝트 이름이나 ID. 없으면 목록의 첫 프로젝트
//   VERCEL_LOG_TRIGGER_URL (선택) 런타임 로그를 받는 동안 한 번 GET 할 내 사이트 주소(예: https://내도메인/api/health). 없으면 SITE_URL
//
// 지키는 것
// - GET만 보낸다. 과거 로그 조회 POST /v1/observability/events, POST /v2/observability/query 는 부르지 않는다.
// - 빌드 로그·런타임 로그 본문은 저장하지 않는다(필드 형식과 집계만).

import {
  loadEnv, optionalEnv, apiBase, registerSecret, registerEnvIdentifiers, redactString, probe, probeStream, skipped, saveDerived, saveSummary, verifySamples,
  getRaw, isoHoursAgo, asArray, field, str, type ProbeResult, type ProbeSpec,
} from "./lib.ts";

const GROUP = "vercel";
const API_DEFAULT = "https://api.vercel.com";
let api = API_DEFAULT;
let runtimeLogReadMs = 20_000;

const results: ProbeResult[] = [];
let authHeaders: Record<string, string> = {};

function requireToken(): string {
  const token = optionalEnv("VERCEL_TOKEN");
  if (!token) {
    console.error("VERCEL_TOKEN이 없다. scripts/stage0/README.md의 안내대로 .env.local에 넣어 줘.");
    process.exit(2);
  }
  return token;
}

function withTeam(path: string, teamId: string | undefined): string {
  if (!teamId) return path;
  return `${path}${path.includes("?") ? "&" : "?"}teamId=${encodeURIComponent(teamId)}`;
}

async function get(file: string, items: string[], label: string, path: string, extra?: Partial<ProbeSpec>): Promise<ProbeResult> {
  const spec: ProbeSpec = { file, items, label, url: `${api}${path}`, headers: authHeaders, ...extra };
  const r = await probe(GROUP, spec);
  results.push(r);
  return r;
}

function registerProject(project: unknown, i: number): void {
  registerSecret(str(field(project, "id")), i === 0 ? "<PROJECT_ID>" : `<PROJECT_ID_${i}>`);
  registerSecret(str(field(project, "name")), i === 0 ? "<PROJECT_NAME>" : `<PROJECT_NAME_${i}>`);
  registerSecret(str(field(project, "accountId")), "<ACCOUNT_ID>");
  const link = field(project, "link");
  registerSecret(str(field(link, "org")), "<GIT_ORG>");
  registerSecret(str(field(link, "repo")), "<GIT_REPO>");
  registerSecret(str(field(link, "repoOwnerId")), "<GIT_OWNER_ID>");
  registerSecret(str(field(link, "repoId")), "<GIT_REPO_ID>");
  registerSecret(str(field(link, "projectNamespace")), "<GIT_ORG>");
  registerSecret(str(field(link, "projectName")), "<GIT_REPO>");
}

function registerDeployment(deployment: unknown): void {
  const team = field(deployment, "team");
  registerSecret(str(field(team, "slug")), "<TEAM_SLUG>");
  registerSecret(str(field(team, "name")), "<TEAM_NAME>");
  registerSecret(str(field(deployment, "url")), "<DEPLOYMENT_URL>");
  const creator = field(deployment, "creator");
  registerSecret(str(field(creator, "uid")), "<USER_ID>");
  registerSecret(str(field(creator, "username")), "<USERNAME>");
  const meta = field(deployment, "meta");
  if (meta !== null && typeof meta === "object") {
    for (const [key, value] of Object.entries(meta as Record<string, unknown>)) {
      if (/(CommitOrg|CommitRepo|Org|Repo|RepoOwner|CommitAuthorLogin|CommitAuthorName)$/.test(key)) registerSecret(str(value), "<GIT_META>");
    }
  }
}

async function account(): Promise<{ defaultTeamId: string | undefined }> {
  await get("12-user", ["C-5", "12장"], "토큰 주인 정보(/v2/user)", "/v2/user");
  const user = field(getRaw(GROUP, "12-user"), "user");
  registerSecret(str(field(user, "id")), "<USER_ID>");
  registerSecret(str(field(user, "username")), "<USERNAME>");
  registerSecret(str(field(user, "name")), "<USER_NAME>");
  const defaultTeamId = str(field(user, "defaultTeamId"));
  registerSecret(defaultTeamId, "<TEAM_ID>");

  await get("12-teams", ["C-5", "12장"], "팀 목록과 플랜(/v2/teams)", "/v2/teams?limit=20");
  asArray(field(getRaw(GROUP, "12-teams"), "teams")).forEach((team, i) => {
    registerSecret(str(field(team, "id")), i === 0 ? "<TEAM_ID>" : `<TEAM_ID_${i}>`);
    registerSecret(str(field(team, "slug")), i === 0 ? "<TEAM_SLUG>" : `<TEAM_SLUG_${i}>`);
    registerSecret(str(field(team, "name")), i === 0 ? "<TEAM_NAME>" : `<TEAM_NAME_${i}>`);
  });
  return { defaultTeamId };
}

/** VERCEL_TEAM_ID에 ID(team_...) 대신 slug나 이름을 넣은 경우, 받아 둔 팀 목록에서 진짜 ID를 찾는다. */
function resolveTeamId(value: string | undefined): string | undefined {
  if (!value || value.startsWith("team_")) return value;
  const team = asArray(field(getRaw(GROUP, "12-teams"), "teams")).find((t) => field(t, "slug") === value || field(t, "name") === value);
  const id = str(field(team, "id"));
  console.log(`       (VERCEL_TEAM_ID가 team_ 형식이 아니다. 팀 목록에서 slug·이름으로 ${id ? "찾아 바꿨다" : "찾지 못해 적힌 값을 그대로 쓴다"})`);
  return id ?? value;
}

async function findProject(defaultTeamId: string | undefined): Promise<{ project?: unknown; teamId?: string | undefined }> {
  const envTeam = resolveTeamId(optionalEnv("VERCEL_TEAM_ID"));
  registerSecret(envTeam, "<TEAM_ID>");
  const attempts: Array<string | undefined> = envTeam ? [envTeam] : [undefined, ...(defaultTeamId ? [defaultTeamId] : [])];
  const wanted = optionalEnv("VERCEL_PROJECT");
  for (const [i, teamId] of attempts.entries()) {
    const file = i === 0 ? "c-5-projects" : "c-5-projects-team";
    await get(file, ["C-5", "H-2a", "12장"], `프로젝트 목록(/v10/projects${teamId ? ", teamId" : ""})`, withTeam("/v10/projects?limit=20", teamId));
    const projects = asArray(field(getRaw(GROUP, file), "projects"));
    projects.forEach(registerProject);
    const project = wanted ? projects.find((p) => str(field(p, "name")) === wanted || str(field(p, "id")) === wanted) : projects[0];
    if (project) return { project, teamId };
  }
  if (wanted) {
    // Project 범위 토큰은 목록이 막혀도 그 프로젝트 하나는 읽을 수 있을 수 있다
    registerSecret(wanted, "<PROJECT_NAME>");
    await get("c-5-project-direct", ["C-5", "12장"], "프로젝트 하나 직접 조회(/v9/projects/{name})", withTeam(`/v9/projects/${encodeURIComponent(wanted)}`, envTeam));
    const project = getRaw(GROUP, "c-5-project-direct");
    if (str(field(project, "id"))) {
      registerProject(project, 0);
      return { project, teamId: envTeam };
    }
  }
  return {};
}

async function projectDetails(projectId: string, teamId: string | undefined): Promise<void> {
  await get("h-2a-domains", ["H-2a", "IN-1", "IN-2"], "프로젝트 도메인(/v9/projects/{id}/domains)", withTeam(`/v9/projects/${projectId}/domains?limit=20`, teamId));
  const domains = asArray(field(getRaw(GROUP, "h-2a-domains"), "domains"));
  domains.forEach((d, i) => {
    registerSecret(str(field(d, "name")), `<DOMAIN_${i}>`);
    registerSecret(str(field(d, "apexName")), `<APEX_${i}>`);
  });
  const siteUrl = optionalEnv("SITE_URL");
  const siteHost = siteUrl ? new URL(siteUrl).hostname : undefined;
  if (siteHost) console.log(`       (SITE_URL이 이 프로젝트 도메인 목록에 ${domains.some((d) => field(d, "name") === siteHost) ? "있다" : "없다"})`);
}

async function deployments(project: unknown, projectId: string, teamId: string | undefined): Promise<string | undefined> {
  await get("op-1-deployments", ["OP-1", "PC-7"], "배포 목록(/v7/deployments)", withTeam(`/v7/deployments?projectId=${projectId}&limit=20`, teamId));
  const list = asArray(field(getRaw(GROUP, "op-1-deployments"), "deployments"));
  list.forEach(registerDeployment);
  const states = list.reduce<Record<string, number>>((acc, d) => {
    const key = `${str(field(d, "target")) ?? "preview"}:${str(field(d, "state")) ?? str(field(d, "readyState")) ?? "?"}:${str(field(d, "readySubstate")) ?? "-"}`;
    return { ...acc, [key]: (acc[key] ?? 0) + 1 };
  }, {});
  saveDerived(GROUP, "op-1-deployments-summary", "배포 상태 집계", ["OP-1"], { count: list.length, by_target_state_substate: states, fields: [...new Set(list.flatMap((d) => Object.keys(d as object)))].sort() });
  const isReady = (d: unknown) => (str(field(d, "readyState")) ?? str(field(d, "state"))) === "READY" && str(field(d, "target")) === "production";
  // READY여도 STAGED면 아직 도메인에 연결되지 않은 배포다. 실제 서비스 중인 배포는 프로젝트의 targets.production에 있고,
  // 최근 목록에는 없을 수 있다.
  const live = field(field(project, "targets"), "production");
  const liveId = str(field(live, "id"));
  saveDerived(GROUP, "op-1-live-deployment", "실제 서비스 중인 배포(targets.production)와 최근 목록 비교", ["OP-1", "PC-7", "AP-4"], {
    found: liveId !== undefined, ready_substate: str(field(live, "readySubstate")) ?? null, in_recent_20: list.some((d) => field(d, "uid") === liveId),
  });
  const ready = list.find(isReady)
    ?? list.find((d) => (str(field(d, "readyState")) ?? str(field(d, "state"))) === "READY");
  const uid = liveId ?? str(field(ready, "uid"));
  if (uid) {
    await get("op-1-build-events", ["OP-1"], "빌드 이벤트(/v3/deployments/{id}/events, 형식만 저장)", withTeam(`/v3/deployments/${uid}/events?limit=50&direction=backward`, teamId), { bodyMode: "shape" });
  }
  return uid;
}

async function runtimeLogs(projectId: string, uid: string | undefined, teamId: string | undefined): Promise<void> {
  const spec: ProbeSpec = {
    file: "ap-4-runtime-logs", items: ["AP-4", "12장"], label: `런타임 로그 스트림(${runtimeLogReadMs / 1000}초, 형식만 저장)`,
    url: "-", headers: authHeaders, bodyMode: "shape",
  };
  if (!uid) {
    results.push(skipped(spec, "READY 상태 배포가 없어 건너뛰었다"));
    return;
  }
  const streamSpec: ProbeSpec = { ...spec, url: `${api}${withTeam(`/v1/projects/${projectId}/deployments/${uid}/runtime-logs`, teamId)}` };
  const triggerUrl = optionalEnv("VERCEL_LOG_TRIGGER_URL") ?? optionalEnv("SITE_URL"); // 사용자가 직접 적은 본인 사이트로만 보낸다
  const trigger = triggerUrl
    ? () => {
      setTimeout(() => {
        fetch(triggerUrl, { redirect: "manual", headers: { "User-Agent": "stackmooa-stage0-probe" }, signal: AbortSignal.timeout(10_000) })
          .then((res) => console.log(`       (로그가 생기도록 내 사이트에 GET 한 번 보냄: ${res.status})`))
          .catch(() => console.log("       (내 사이트 GET 실패. 로그가 비어 있을 수 있다)"));
      }, 2000);
    }
    : undefined;
  const r = await probeStream(GROUP, streamSpec, runtimeLogReadMs, trigger);
  results.push(r);
  const rows = asArray(getRaw(GROUP, "ap-4-runtime-logs"));
  const count = (key: string) => rows.reduce<Record<string, number>>((acc, row) => {
    const value = str(field(row, key)) ?? "null";
    return { ...acc, [value]: (acc[value] ?? 0) + 1 };
  }, {});
  saveDerived(GROUP, "ap-4-runtime-logs-summary", "런타임 로그 집계(본문 제외)", ["AP-4"], {
    rows: rows.length,
    by_level: count("level"),
    by_source: count("source"),
    by_status: count("responseStatusCode"),
    note: "스트림은 열린 시점 10초 전부터 읽는다(문서). 받는 동안 트래픽이 없으면 비어 있는 것이 정상이다.",
  });
}

/** Project 범위 토큰은 계정·팀 API를 못 읽는다. 플랜을 프로젝트 응답에서 알 수 있는지, teamId 없이도 되는지 본다. */
async function projectScope(project: unknown, projectId: string): Promise<void> {
  const plans = asArray(field(project, "latestDeployments")).map((d) => str(field(d, "plan")) ?? "없음");
  saveDerived(GROUP, "12-plan", "프로젝트 응답의 latestDeployments[].plan", ["12장", "C-5"], { plans: [...new Set(plans)] });
  await get("c-5-project-without-team", ["C-5", "12장"], "teamId 없이 프로젝트 조회(형식만 저장)", `/v9/projects/${projectId}`, { bodyMode: "shape" });
}

async function usage(teamId: string | undefined): Promise<void> {
  const params = new URLSearchParams({ from: isoHoursAgo(24 * 7), to: new Date().toISOString() });
  await get("12-billing-charges", ["OP-9", "12장"], "사용량·비용(/v1/billing/charges, Hobby 제공 여부)", withTeam(`/v1/billing/charges?${params.toString()}`, teamId));
  results.push(skipped(
    { file: "ap-4-historical-logs", items: ["AP-4", "12장"], label: "과거 런타임 로그 POST /v1/observability/events", url: "-" },
    "공개 명세에 없는 POST라 부르지 않았다",
  ));
}

async function main(): Promise<void> {
  loadEnv();
  api = apiBase(API_DEFAULT, "STAGE0_VERCEL_API_BASE");
  runtimeLogReadMs = Number(optionalEnv("STAGE0_RUNTIME_LOG_MS") ?? runtimeLogReadMs);
  const token = requireToken();
  registerSecret(token, "<TOKEN>");
  registerEnvIdentifiers();
  authHeaders = { Authorization: `Bearer ${token}` };
  console.log("Vercel 실측 시작 (GET만, 토큰 값은 출력하지 않는다)\n");

  const { defaultTeamId } = await account();
  const { project, teamId } = await findProject(defaultTeamId);
  const projectId = str(field(project, "id"));
  if (!projectId) {
    console.log("\n프로젝트를 찾지 못했다. 토큰 범위와 VERCEL_TEAM_ID·VERCEL_PROJECT를 확인해 줘.");
  } else {
    await projectScope(project, projectId);
    await projectDetails(projectId, teamId);
    const deploymentId = await deployments(project, projectId, teamId);
    await runtimeLogs(projectId, deploymentId, teamId);
    await usage(teamId);
  }
  saveSummary(GROUP, results);
  const clean = verifySamples(GROUP);
  console.log(`\n결과: 성공 ${results.filter((r) => r.ok).length} / 전체 ${results.length}. 요약은 docs/stage0/samples/${GROUP}/_summary.json`);
  if (!clean) process.exitCode = 3;
}

main().catch((error: unknown) => {
  console.error(`실행 실패: ${redactString(error instanceof Error ? error.message : "알 수 없는 오류")}`);
  process.exitCode = 1;
});

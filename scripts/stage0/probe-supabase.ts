// Supabase Management API 실측: C-3, SB-1~7(SB-7은 probe-external), DB-5~7, OP-1, OP-4, 12장
// 실행: node scripts/stage0/probe-supabase.ts
//
// 필요한 값(.env.local 또는 환경 변수, 값은 출력하지 않는다)
//   SUPABASE_ACCESS_TOKEN  범위 지정 개인 액세스 토큰(sbp_fc...), 아래 권한을 모두 "Read only"로
//   SUPABASE_PROJECT_REF   (선택) 실측할 프로젝트. 없으면 목록의 첫 프로젝트
//
// 지키는 것
// - GET만 보낸다. POST /database/query/read-only 는 읽기 전용이어도 POST라서 이 스크립트에서 부르지 않는다.
// - service_role·secret 키를 쓰는 경로(<ref>.supabase.co/customer/v1/privileged/metrics)는 부르지 않는다.
// - 로그 조회는 값 대신 집계와 필드 이름 목록만 가져온다. 24시간 범위, 쿼리 수를 최소로.

import {
  loadEnv, optionalEnv, apiBase, registerSecret, registerEnvIdentifiers, redactString, probe, skipped, saveDerived, saveSummary, verifySamples, getRaw,
  isoHoursAgo, asArray, field, str, type ProbeResult, type ProbeSpec,
} from "./lib.ts";

const GROUP = "supabase";
const API_DEFAULT = "https://api.supabase.com";
let api = API_DEFAULT;
const HEALTH_SERVICES = "auth,db,db_postgres_user,pooler,realtime,rest,storage";

function requireToken(): string {
  const token = optionalEnv("SUPABASE_ACCESS_TOKEN");
  if (!token) {
    console.error("SUPABASE_ACCESS_TOKEN이 없다. scripts/stage0/README.md의 안내대로 .env.local에 넣어 줘.");
    process.exit(2);
  }
  if (!token.startsWith("sbp_")) console.warn("주의: Supabase 개인 액세스 토큰 형식(sbp_...)이 아니다. service_role·secret 키는 넣지 않는다.");
  if (token.startsWith("sbp_") && !token.startsWith("sbp_fc")) console.warn("주의: 범위 지정 토큰(sbp_fc...)이 아닌 것 같다. 계정 전체 권한(Legacy) 토큰은 권하지 않는다.");
  return token;
}

const results: ProbeResult[] = [];
let authHeaders: Record<string, string> = {};

async function get(file: string, items: string[], label: string, path: string, extra?: Partial<ProbeSpec>): Promise<ProbeResult> {
  const spec: ProbeSpec = { file, items, label, url: `${api}${path}`, headers: authHeaders, ...extra };
  const r = await probe(GROUP, spec);
  results.push(r);
  return r;
}

/** 점검 결과의 테이블·함수·정책 이름을 가린다. 점검 종류(name, title, level)와 숫자 근거는 남긴다. */
function sanitizeLints(body: unknown): unknown {
  const lints = field(body, "lints");
  if (!Array.isArray(lints)) return body;
  const maskMetadata = (metadata: unknown): unknown => {
    if (metadata === null || typeof metadata !== "object") return metadata;
    return Object.fromEntries(Object.entries(metadata).map(([key, value]) => [key, key === "type" || typeof value === "number" || typeof value === "boolean" ? value : "<IDENT>"]));
  };
  return {
    ...(body as Record<string, unknown>),
    lints: lints.map((lint) => ({ ...(lint as Record<string, unknown>), detail: "<DETAIL>", cache_key: "<CACHE_KEY>", metadata: maskMetadata(field(lint, "metadata")) })),
  };
}

/** 샘플은 20개까지만 남으므로 종류·등급·분류별 개수를 전체 응답에서 센다(HEALTH 결과가 오는지 확인용). */
function saveLintSummary(file: string, items: string[]): void {
  const lints = asArray(field(getRaw(GROUP, file), "lints"));
  const countBy = (keyOf: (lint: unknown) => string) => lints.reduce<Record<string, number>>((acc, lint) => ({ ...acc, [keyOf(lint)]: (acc[keyOf(lint)] ?? 0) + 1 }), {});
  saveDerived(GROUP, `${file}-counts`, "Advisors 종류별 개수(전체 응답 기준)", items, {
    count: lints.length,
    by_category: countBy((l) => asArray(field(l, "categories")).join("+")),
    by_level: countBy((l) => str(field(l, "level")) ?? "?"),
    by_name: countBy((l) => `${str(field(l, "level"))}:${str(field(l, "name"))}`),
    metadata_keys: [...new Set(lints.flatMap((l) => Object.keys((field(l, "metadata") as object | null) ?? {})))],
  });
}

/** 제약 이름에는 테이블 이름이 들어 있다. 뽑혔는지와 건수만 남긴다. */
function sanitizeConstraints(body: unknown): unknown {
  const rows = field(body, "result");
  if (!Array.isArray(rows)) return body;
  return { ...(body as Record<string, unknown>), result: rows.map((row) => ({ ...(row as Record<string, unknown>), constraint_name: field(row, "constraint_name") ? "<CONSTRAINT>" : "" })) };
}

/** 함수 이름은 "api"처럼 흔한 단어일 수 있어, 전체 치환 대신 이 응답의 해당 칸만 가린다. */
function sanitizeFunctions(body: unknown): unknown {
  if (!Array.isArray(body)) return body;
  return body.map((fn, i) => ({
    ...(fn as Record<string, unknown>), slug: `<FUNCTION_${i}>`, name: `<FUNCTION_${i}>`, entrypoint_path: "<PATH>", import_map_path: "<PATH>",
  }));
}

function logsPath(ref: string, sql: string): string {
  const params = new URLSearchParams({ sql, iso_timestamp_start: isoHoursAgo(24), iso_timestamp_end: new Date().toISOString() });
  return `/v1/projects/${ref}/analytics/endpoints/logs?${params.toString()}`;
}

/** 로그 응답은 HTTP 200이어도 본문 error에 실패가 담길 수 있다. */
function logError(file: string): string | undefined {
  const raw = getRaw(GROUP, file);
  const error = field(raw, "error");
  if (error === undefined || error === null || error === "") return undefined;
  return typeof error === "string" ? error : JSON.stringify(error).slice(0, 300);
}

async function logQuery(ref: string, file: string, items: string[], label: string, sql: string, extra?: Partial<ProbeSpec>): Promise<boolean> {
  const r = await get(file, items, label, logsPath(ref, sql), extra);
  const bodyError = logError(file);
  if (!r.ok || !bodyError) return r.ok;
  results[results.indexOf(r)] = { ...r, ok: false, error: `본문 error: ${bodyError}` };
  console.log(`       └ HTTP ${r.status}이지만 본문에 error가 있다: ${redactString(bodyError).slice(0, 200)}`);
  return false;
}

function registerProjectSecrets(project: unknown, index: number): void {
  registerSecret(str(field(project, "ref")) ?? str(field(project, "id")), index === 0 ? "<PROJECT_REF>" : `<PROJECT_REF_${index}>`);
  registerSecret(str(field(project, "name")), index === 0 ? "<PROJECT_NAME>" : `<PROJECT_NAME_${index}>`);
  registerSecret(str(field(project, "organization_id")), "<ORG_ID>");
  registerSecret(str(field(project, "organization_slug")), "<ORG_SLUG>");
}

async function discover(): Promise<{ ref: string | undefined; orgSlug: string | undefined }> {
  await get("c-3-projects", ["C-3", "H-2a"], "프로젝트 목록(자동 탐색)", "/v1/projects");
  const projects = asArray(getRaw(GROUP, "c-3-projects"));
  projects.forEach(registerProjectSecrets);

  await get("c-3-organizations", ["C-3", "SB-2"], "조직 목록", "/v1/organizations");
  const orgs = asArray(getRaw(GROUP, "c-3-organizations"));
  orgs.forEach((org, i) => {
    registerSecret(str(field(org, "id")), i === 0 ? "<ORG_ID>" : `<ORG_ID_${i}>`);
    registerSecret(str(field(org, "slug")), i === 0 ? "<ORG_SLUG>" : `<ORG_SLUG_${i}>`);
    registerSecret(str(field(org, "name")), i === 0 ? "<ORG_NAME>" : `<ORG_NAME_${i}>`);
  });

  const wanted = optionalEnv("SUPABASE_PROJECT_REF");
  const project = wanted ? projects.find((p) => str(field(p, "ref")) === wanted || str(field(p, "id")) === wanted) : projects[0];
  const ref = wanted ?? str(field(project, "ref")) ?? str(field(project, "id"));
  registerSecret(ref, "<PROJECT_REF>");
  const orgSlug = str(field(project, "organization_slug")) ?? str(field(orgs[0], "slug")) ?? str(field(orgs[0], "id"));
  return { ref, orgSlug };
}

async function projectState(ref: string, orgSlug: string | undefined): Promise<void> {
  await get("sb-1-project", ["SB-1", "SB-2"], "프로젝트 상태(status)", `/v1/projects/${ref}`);
  registerProjectSecrets(getRaw(GROUP, "sb-1-project"), 0);
  await get("sb-1-health", ["SB-1"], "서비스별 헬스", `/v1/projects/${ref}/health?services=${HEALTH_SERVICES}`);
  if (orgSlug) {
    await get("sb-2-organization", ["SB-2"], "조직 플랜(plan)", `/v1/organizations/${orgSlug}`);
  } else {
    results.push(skipped({ file: "sb-2-organization", items: ["SB-2"], label: "조직 플랜(plan)", url: "-" }, "조직 slug를 찾지 못했다"));
  }
  await get("sb-2-requests-count", ["SB-2"], "최근 요청 수(usage.api-requests-count)", `/v1/projects/${ref}/analytics/endpoints/usage.api-requests-count`);
  await get("sb-4-api-counts-7day", ["SB-4", "SB-2", "D-7"], "서비스별 요청 수 7일(usage.api-counts)", `/v1/projects/${ref}/analytics/endpoints/usage.api-counts?interval=7day`);
  await get("sb-4-api-counts-1hr", ["SB-4"], "서비스별 요청 수 1시간(usage.api-counts)", `/v1/projects/${ref}/analytics/endpoints/usage.api-counts?interval=1hr`);
  await get("sb-3-advisors-security", ["SB-3"], "Security Advisors(실험적)", `/v1/projects/${ref}/advisors/security`, { sanitize: sanitizeLints });
  saveLintSummary("sb-3-advisors-security", ["SB-3"]);
  await get("sb-8-advisors-performance", ["SB-8", "12장"], "Performance Advisors(실험적, P1)", `/v1/projects/${ref}/advisors/performance`, { sanitize: sanitizeLints });
  saveLintSummary("sb-8-advisors-performance", ["SB-8", "SB-3"]);
}

async function logs(ref: string): Promise<void> {
  // 1) 소스별 건수. 필터 열 이름이 source인지 source_name인지 여기서 정한다(문서끼리 다르다).
  const countSql = (column: string) => `select ${column} as src, count() as n from logs group by src order by n desc`;
  const sourceWorks = await logQuery(ref, "logs-0-sources", ["DB-5", "SB-4", "SB-5", "SB-6", "12장"], "로그 소스별 건수(24시간, 열 이름 source)", countSql("source"));
  const column = sourceWorks ? "source" : "source_name";
  if (!sourceWorks) {
    const altWorks = await logQuery(ref, "logs-0-sources-alt", ["12장"], "로그 소스별 건수(열 이름 source_name 시도)", countSql(column));
    if (!altWorks) {
      console.log("로그 조회가 되지 않아 나머지 로그 집계를 건너뛴다.");
      return;
    }
  }

  // 2) 소스별 필드 이름(값 없이). 실패해도 나머지는 계속한다.
  await logQuery(ref, "logs-1-attribute-keys", ["DB-5", "SB-4", "SB-5", "SB-6", "12장"], "소스별 log_attributes 필드 이름",
    `select ${column} as src, arrayStringConcat(arraySort(groupUniqArrayArray(mapKeys(log_attributes))), ',') as attribute_keys from logs group by src`);

  await logQuery(ref, "db-5-sqlstate", ["DB-5"], "DB 에러 SQLSTATE별 건수",
    `select log_attributes['parsed.sql_state_code'] as sqlstate, log_attributes['parsed.error_severity'] as severity, count() as n from logs where ${column} = 'postgres_logs' and log_attributes['parsed.sql_state_code'] != '' group by sqlstate, severity order by n desc limit 50`);

  await logQuery(ref, "db-5-unique-violation", ["DB-5", "PC-5"], "중복 키(23505) 제약 이름별 건수",
    `select extract(event_message, 'unique constraint "([^"]+)"') as constraint_name, count() as n from logs where ${column} = 'postgres_logs' and log_attributes['parsed.sql_state_code'] = '23505' group by constraint_name order by n desc limit 20`, { sanitize: sanitizeConstraints });

  await logQuery(ref, "sb-4-edge-status", ["SB-4"], "Data API(게이트웨이) 상태 코드·응답 시간",
    `select toInt32OrZero(log_attributes['response.status_code']) as status, count() as n, round(avg(toFloat64OrZero(log_attributes['response.origin_time'])), 1) as avg_origin_ms, round(quantile(0.95)(toFloat64OrZero(log_attributes['response.origin_time'])), 1) as p95_origin_ms from logs where ${column} = 'edge_logs' group by status order by n desc limit 30`);

  await logQuery(ref, "sb-4-edge-paths", ["SB-4", "PC-5"], "Data API 경로 종류별 건수(경로 앞부분만)",
    `select log_attributes['request.method'] as method, arrayStringConcat(arraySlice(splitByChar('/', log_attributes['request.path']), 1, 3), '/') as path_prefix, count() as n from logs where ${column} = 'edge_logs' group by method, path_prefix order by n desc limit 30`);

  await logQuery(ref, "sb-5-auth", ["SB-5"], "Auth 경로·상태·이벤트별 건수",
    `select log_attributes['path'] as path, log_attributes['status'] as status, log_attributes['auth_event.action'] as action, count() as n from logs where ${column} = 'auth_logs' group by path, status, action order by n desc limit 40`);

  await logQuery(ref, "sb-6-function-edge", ["SB-6"], "Edge Functions 상태·실행 시간",
    `select toInt32OrZero(log_attributes['response.status_code']) as status, count() as n, round(quantile(0.95)(toFloat64OrZero(log_attributes['execution_time_ms'])), 1) as p95_execution_ms from logs where ${column} = 'function_edge_logs' group by status order by n desc limit 20`);
}

async function metricsAndDisk(ref: string, orgSlug: string | undefined): Promise<void> {
  const metrics = await get("db-7-metrics", ["DB-7", "DB-6", "12장"], "Prometheus 지표(베타, PAT Logs 읽기)", `/v1/projects/${ref}/analytics/metrics`);
  const text = getRaw(GROUP, "db-7-metrics");
  if (metrics.ok && typeof text === "string") {
    const names = new Map<string, { type?: string; help?: string; series: number }>();
    for (const line of text.split("\n")) {
      const [, kind, name, about] = /^# (HELP|TYPE) (\S+) (.*)$/.exec(line) ?? [];
      if (name !== undefined && about !== undefined) {
        const entry = names.get(name) ?? { series: 0 };
        if (kind === "TYPE") entry.type = about; else entry.help = about;
        names.set(name, entry);
        continue;
      }
      const sample = /^[a-zA-Z_:][a-zA-Z0-9_:]*/.exec(line)?.[0];
      if (sample) {
        const base = sample.replace(/_(bucket|sum|count|total|created)$/, "");
        const entry = names.get(sample) ?? names.get(base) ?? { series: 0 };
        entry.series += 1;
        if (!names.has(sample) && !names.has(base)) names.set(sample, entry);
      }
    }
    const families = [...names.entries()].map(([name, v]) => ({ name, ...v })).sort((a, b) => a.name.localeCompare(b.name));
    const pick = (re: RegExp) => families.filter((f) => re.test(f.name)).map((f) => f.name);
    saveDerived(GROUP, "db-7-metrics-families", "Prometheus 지표 이름 목록(값 제외)", ["DB-7", "DB-6"], {
      family_count: families.length,
      total_lines: text.split("\n").length,
      candidates: {
        cpu: pick(/cpu/i), memory: pick(/mem/i), disk: pick(/disk|filesystem|fs_/i), io: pick(/io|disk_(read|written)/i),
        connections: pick(/conn|backend|pgbouncer|supavisor/i), database_size: pick(/size|bytes/i),
      },
      families,
    });
  }
  await get("db-6-disk-util", ["DB-6", "12장"], "디스크 사용량(config/disk/util)", `/v1/projects/${ref}/config/disk/util`);
  await get("db-6-readonly", ["DB-6", "12장"], "읽기 전용 모드 상태(readonly)", `/v1/projects/${ref}/readonly`);
  if (orgSlug) {
    const params = new URLSearchParams({ start_at: isoHoursAgo(24 * 7), end_at: new Date().toISOString(), project_refs: ref });
    await get("db-6-usage-meter-db-size", ["DB-6", "OP-9"], "조직 사용량 미터 database_size(v2, 알파)", `/v2/organizations/${orgSlug}/usage/meters/database_size?${params.toString()}`);
  }
  results.push(skipped(
    { file: "db-6-read-only-query", items: ["DB-6", "12장"], label: "POST /database/query/read-only (pg_database_size)", url: "-" },
    "POST라서 이 실측에서는 부르지 않았다(사용자 확인 필요)",
  ));
}

async function operations(ref: string): Promise<void> {
  await get("op-4-backups", ["OP-4", "PC-14"], "백업 목록", `/v1/projects/${ref}/database/backups`);
  await get("sb-6-functions", ["SB-6", "OP-1", "H-2a"], "Edge Functions 목록(version·updated_at)", `/v1/projects/${ref}/functions`, { sanitize: sanitizeFunctions });
  const functions = asArray(getRaw(GROUP, "sb-6-functions"));
  const firstId = str(field(functions[0], "id"));
  if (firstId) {
    await get("sb-6-combined-stats", ["SB-6"], "함수 통계(functions.combined-stats, 1day)", `/v1/projects/${ref}/analytics/endpoints/functions.combined-stats?interval=1day&function_id=${encodeURIComponent(firstId)}`);
  } else {
    results.push(skipped({ file: "sb-6-combined-stats", items: ["SB-6"], label: "함수 통계(functions.combined-stats)", url: "-" }, "Edge Function이 없어 건너뛰었다"));
  }
}

async function main(): Promise<void> {
  loadEnv();
  api = apiBase(API_DEFAULT, "STAGE0_SUPABASE_API_BASE");
  const token = requireToken();
  registerSecret(token, "<TOKEN>");
  registerEnvIdentifiers();
  authHeaders = { Authorization: `Bearer ${token}` };

  console.log("Supabase 실측 시작 (GET만, 토큰 값은 출력하지 않는다)\n");
  const { ref, orgSlug } = await discover();
  if (!ref) {
    console.log("\n프로젝트를 찾지 못했다. 토큰의 Projects 읽기 권한과 SUPABASE_PROJECT_REF를 확인해 줘.");
  } else {
    await projectState(ref, orgSlug);
    await logs(ref);
    await metricsAndDisk(ref, orgSlug);
    await operations(ref);
  }
  saveSummary(GROUP, results);
  const clean = verifySamples(GROUP);
  const okCount = results.filter((r) => r.ok).length;
  console.log(`\n결과: 성공 ${okCount} / 전체 ${results.length}. 요약은 docs/stage0/samples/${GROUP}/_summary.json`);
  if (!clean) process.exitCode = 3;
}

main().catch((error: unknown) => {
  console.error(`실행 실패: ${redactString(error instanceof Error ? error.message : "알 수 없는 오류")}`);
  process.exitCode = 1;
});

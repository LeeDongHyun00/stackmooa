// 앱 PC에서 하는 외부 확인 실측: IN-1(외부 접속), IN-2(TLS), IN-3(DNS), SE-5(노출 파일), SB-7(상태 페이지)
// 토큰이 필요 없다. 실행: node scripts/stage0/probe-external.ts
//
// - SITE_URL(.env.local)이 있으면 그 사이트를 확인한다. 사용자 본인 사이트만 넣는다.
// - SITE_URL이 없으면 IN-1~3은 https://example.com 으로 "측정 방법이 이 PC에서 동작하는지"만 확인하고,
//   SE-5는 건너뛴다(남의 사이트에 민감 경로 요청을 보내지 않는다).
// - SE-5는 응답 본문을 저장하지 않는다. 상태 코드, 길이, 서명 일치 여부만 남긴다.

import { request } from "node:https";
import type { IncomingMessage } from "node:http";
import type { TLSSocket, DetailedPeerCertificate } from "node:tls";
import { promises as dns } from "node:dns";
import { createHash, randomUUID } from "node:crypto";
import {
  loadEnv, optionalEnv, registerEnvIdentifiers, registerHost, redact, redactString, probe, saveDerived, saveSummary, verifySamples,
  sleep, getRaw, asArray, field, str, type ProbeResult, type ProbeSpec,
} from "./lib.ts";

const GROUP = "external";
const FALLBACK_URL = "https://example.com/";
const MAX_REDIRECTS = 3;
const MAX_BODY_BYTES = 512_000;

interface Timing {
  url: string;
  status?: number | undefined;
  location?: string | undefined;
  contentType?: string | undefined;
  bodyBytes: number;
  bodySha256?: string | undefined;
  keywordFound?: boolean | undefined;
  dnsMs?: number | undefined;
  connectMs?: number | undefined;
  tlsMs?: number | undefined;
  ttfbMs?: number | undefined;
  totalMs: number;
  tls?: CertSummary | undefined;
  errorCode?: string | undefined;
  errorMessage?: string | undefined;
  body?: Buffer | undefined; // 메모리에서만 쓴다. 샘플에 넣지 않는다.
}

interface CertSummary {
  subjectCN?: string | undefined;
  issuerO?: string | undefined;
  issuerCN?: string | undefined;
  validFrom?: string | undefined;
  validTo?: string | undefined;
  daysLeft?: number | undefined;
  sanCount?: number | undefined;
  sanIncludesHost?: boolean | undefined;
  chainLength: number;
  chainIssuers: string[];
  authorized: boolean;
  authorizationError?: string | undefined;
  protocol?: string | null | undefined;
}

function summarizeCert(socket: TLSSocket, host: string): CertSummary {
  const cert = socket.getPeerCertificate(true) as DetailedPeerCertificate;
  const chainIssuers: string[] = [];
  let current: DetailedPeerCertificate | undefined = cert;
  const seen = new Set<string>();
  while (current && current.fingerprint256 && !seen.has(current.fingerprint256)) {
    seen.add(current.fingerprint256);
    chainIssuers.push(String(current.issuer?.O ?? current.issuer?.CN ?? "?"));
    current = current.issuerCertificate;
  }
  const san = typeof cert.subjectaltname === "string" ? cert.subjectaltname.split(", ") : [];
  const validTo = cert.valid_to ? new Date(cert.valid_to) : undefined;
  return {
    subjectCN: typeof cert.subject?.CN === "string" ? cert.subject.CN : undefined,
    issuerO: typeof cert.issuer?.O === "string" ? cert.issuer.O : undefined,
    issuerCN: typeof cert.issuer?.CN === "string" ? cert.issuer.CN : undefined,
    validFrom: cert.valid_from ? new Date(cert.valid_from).toISOString() : undefined,
    validTo: validTo?.toISOString(),
    daysLeft: validTo ? Math.floor((validTo.getTime() - Date.now()) / 86_400_000) : undefined,
    sanCount: san.length,
    sanIncludesHost: san.some((entry) => {
      const name = entry.replace(/^DNS:/, "");
      return name === host || (name.startsWith("*.") && host.endsWith(name.slice(1)) && host.split(".").length === name.split(".").length);
    }),
    chainLength: chainIssuers.length,
    chainIssuers,
    authorized: socket.authorized,
    authorizationError: socket.authorizationError ? String(socket.authorizationError) : undefined,
    protocol: socket.getProtocol(),
  };
}

/** 단계별 시간(DNS·연결·TLS·첫 응답)을 재는 GET 한 번. 리다이렉트는 따라가지 않는다. */
function timedGet(url: string, keyword?: string): Promise<Timing> {
  return new Promise((resolveTiming) => {
    const t0 = performance.now();
    const since = () => Math.round(performance.now() - t0);
    const timing: Timing = { url, bodyBytes: 0, totalMs: 0 };
    const host = new URL(url).hostname;
    const req = request(url, {
      method: "GET",
      agent: false, // 매번 새 연결: DNS·TLS 시간을 매번 잰다
      timeout: 15_000,
      headers: { "User-Agent": "stackmooa-stage0-probe", Accept: "text/html,application/json;q=0.9,*/*;q=0.8" },
    }, (res: IncomingMessage) => {
      timing.ttfbMs = since();
      timing.status = res.statusCode;
      timing.location = typeof res.headers.location === "string" ? res.headers.location : undefined;
      timing.contentType = res.headers["content-type"];
      const chunks: Buffer[] = [];
      res.on("data", (chunk: Buffer) => {
        timing.bodyBytes += chunk.length;
        if (timing.bodyBytes <= MAX_BODY_BYTES) chunks.push(chunk);
      });
      res.on("end", () => {
        const body = Buffer.concat(chunks);
        timing.body = body;
        timing.bodySha256 = createHash("sha256").update(body).digest("hex").slice(0, 16);
        if (keyword) timing.keywordFound = body.toString("utf8").includes(keyword);
        timing.totalMs = since();
        resolveTiming(timing);
      });
    });
    req.on("socket", (socket) => {
      socket.on("lookup", () => { timing.dnsMs = since(); });
      socket.on("connect", () => { timing.connectMs = since(); });
      socket.on("secureConnect", () => {
        timing.tlsMs = since();
        timing.tls = summarizeCert(socket as TLSSocket, host);
      });
    });
    req.on("timeout", () => req.destroy(Object.assign(new Error("timeout"), { code: "ETIMEDOUT" })));
    req.on("error", (error: NodeJS.ErrnoException) => {
      timing.errorCode = error.code;
      timing.errorMessage = error.message;
      timing.totalMs = since();
      resolveTiming(timing);
    });
    req.end();
  });
}

function publicTiming(t: Timing): Record<string, unknown> {
  const { body: _body, ...rest } = t;
  return redact(rest) as Record<string, unknown>;
}

function save(file: string, label: string, items: string[], data: unknown): void {
  saveDerived(GROUP, file, label, items, data);
}

function resultOf(file: string, label: string, items: string[], ok: boolean, ms: number, status: ProbeResult["status"], note?: string, error?: string): ProbeResult {
  const r: ProbeResult = { file, items, label, endpoint: "-", status, ok, ms, rateLimit: {}, bodyKind: "json", note, error };
  console.log(`${ok ? "OK  " : "FAIL"} ${String(status).padEnd(13)} ${String(ms).padStart(6)}ms  [${items.join(",")}] ${label}${note ? ` — ${note}` : ""}`);
  if (error) console.log(`       └ ${redactString(error)}`);
  return r;
}

// IN-1 + IN-2: 외부 접속(리다이렉트 추적)과 TLS
async function checkSite(siteUrl: string, keyword: string | undefined, isFallback: boolean): Promise<ProbeResult[]> {
  const hops: Timing[] = [];
  let url = siteUrl;
  for (let i = 0; i <= MAX_REDIRECTS; i += 1) {
    const t = await timedGet(url, keyword);
    hops.push(t);
    if (!t.status || t.status < 300 || t.status >= 400 || !t.location) break;
    const next = new URL(t.location, url);
    // 다른 사이트로 넘어가는 리다이렉트는 따라가지 않는다(본인 사이트에만 요청한다). www 유무 차이는 같은 사이트로 본다.
    const bare = (host: string) => host.replace(/^www\./, "");
    if (next.protocol !== "https:" || bare(next.hostname) !== bare(new URL(siteUrl).hostname)) {
      registerHost(next.hostname, "<REDIRECT_HOST>", "<REDIRECT_APEX>");
      break;
    }
    url = next.toString();
  }
  const [first, last] = [hops[0], hops.at(-1)];
  if (!first || !last) throw new Error("접속을 한 번도 하지 않았다.");
  const tls = hops.find((h) => h.tls)?.tls;
  const tag = isFallback ? "도구 동작 확인용(example.com), 내 서비스 실측 아님" : undefined;
  save("in-1-http", "외부 접속 확인(리다이렉트 추적)", ["IN-1"], { fallback: isFallback, hops: hops.map(publicTiming) });
  save("in-2-tls", "TLS 인증서", ["IN-2"], { fallback: isFallback, tls: tls ?? null, error: first.errorCode ?? null });
  const ok1 = last.status !== undefined && last.status >= 200 && last.status < 300 && (keyword === undefined || last.keywordFound === true);
  const r1 = resultOf("in-1-http", "외부 접속 확인", ["IN-1"], ok1, last.totalMs, last.status ?? "network-error",
    [tag, `DNS ${last.dnsMs ?? "-"}ms / 연결 ${last.connectMs ?? "-"}ms / TLS ${last.tlsMs ?? "-"}ms / 첫 응답 ${last.ttfbMs ?? "-"}ms, 리다이렉트 ${hops.length - 1}회${keyword ? `, 키워드 ${last.keywordFound ? "있음" : "없음"}` : ""}`].filter(Boolean).join(" · "),
    last.errorCode ? `${last.errorCode} ${redactString(last.errorMessage ?? "")}` : undefined);
  const r2 = resultOf("in-2-tls", "TLS 인증서", ["IN-2"], tls?.authorized === true, 0, tls ? 200 : "network-error",
    tls ? [tag, `만료까지 ${tls.daysLeft}일, 발급자 ${tls.issuerO ?? tls.issuerCN}, 체인 ${tls.chainLength}단계, ${tls.protocol}, 호스트 일치 ${tls.sanIncludesHost}`].filter(Boolean).join(" · ") : tag,
    tls?.authorizationError ?? first.errorCode);
  return [r1, r2];
}

// IN-3: 시스템 리졸버와 공개 리졸버의 결과 비교
async function checkDns(host: string, isFallback: boolean): Promise<ProbeResult> {
  const started = Date.now();
  const resolverOf = (servers: string[]) => { const r = new dns.Resolver({ timeout: 5000, tries: 2 }); r.setServers(servers); return r; };
  const settle = async <T>(p: Promise<T>): Promise<T | string> => { try { return await p; } catch (e) { return (e as NodeJS.ErrnoException).code ?? "ERROR"; } };
  const system = await settle(dns.lookup(host, { all: true }).then((rows) => rows.map((r) => r.address).sort()));
  const publicResults: Record<string, unknown> = {};
  for (const [name, servers] of [["cloudflare", ["1.1.1.1"]], ["google", ["8.8.8.8"]]] as const) {
    const r = resolverOf([...servers]);
    publicResults[name] = {
      a: await settle(r.resolve4(host).then((x) => x.sort())),
      aaaa: await settle(r.resolve6(host).then((x) => x.sort())),
      cname: await settle(r.resolveCname(host)),
    };
  }
  const systemV4 = Array.isArray(system) ? system.filter((ip) => ip.includes(".")) : [];
  const cfA = (publicResults.cloudflare as { a: unknown }).a;
  const sameAsPublic = Array.isArray(cfA) && systemV4.length > 0 && systemV4.every((ip) => (cfA as string[]).includes(ip));
  save("in-3-dns", "DNS 해석 비교", ["IN-3"], {
    fallback: isFallback,
    system_lookup: Array.isArray(system) ? { count: system.length, v4: systemV4.length } : system,
    public: publicResults,
    system_v4_subset_of_cloudflare_a: sameAsPublic,
    note: "IP는 가렸다. 일치 여부는 가리기 전에 계산했다. CDN은 지역마다 다른 IP를 줄 수 있어 불일치가 곧 오류는 아니다.",
  });
  return resultOf("in-3-dns", "DNS 해석 비교", ["IN-3"], Array.isArray(system), Date.now() - started, Array.isArray(system) ? 200 : "network-error",
    `${isFallback ? "도구 동작 확인용 · " : ""}시스템 ${Array.isArray(system) ? system.length : 0}개, 공개 리졸버와 일치 ${sameAsPublic}`);
}

// SE-5: 노출되면 안 되는 파일. 본문은 저장하지 않는다.
const EXPOSURE_PATHS: Array<{ path: string; signature: RegExp }> = [
  { path: "/.env", signature: /^[A-Z_][A-Z0-9_]*\s*=/m },
  { path: "/.env.local", signature: /^[A-Z_][A-Z0-9_]*\s*=/m },
  { path: "/.env.production", signature: /^[A-Z_][A-Z0-9_]*\s*=/m },
  { path: "/.git/HEAD", signature: /^ref: refs\//m },
  { path: "/.git/config", signature: /^\[core\]/m },
  { path: "/.DS_Store", signature: /Bud1/ },
  { path: "/backup.sql", signature: /(CREATE TABLE|INSERT INTO|PostgreSQL database dump)/i },
];

async function checkExposure(siteUrl: string): Promise<ProbeResult> {
  const started = Date.now();
  const origin = new URL(siteUrl).origin;
  const baseline = await timedGet(`${origin}/stackmooa-baseline-${randomUUID().slice(0, 8)}`);
  const rows: Array<Record<string, unknown>> = [];
  let exposed = 0;
  for (const { path, signature } of EXPOSURE_PATHS) {
    await sleep(500);
    const t = await timedGet(`${origin}${path}`);
    const text = t.body?.subarray(0, 4096).toString("latin1") ?? "";
    const signatureMatch = t.status === 200 && signature.test(text);
    const sameAsBaseline = t.status === baseline.status && t.bodySha256 === baseline.bodySha256;
    if (signatureMatch && !sameAsBaseline) exposed += 1;
    rows.push({ path, status: t.status ?? t.errorCode, content_type: t.contentType, body_bytes: t.bodyBytes, signature_match: signatureMatch, same_as_baseline_404: sameAsBaseline });
  }
  save("se-5-exposure", "노출되면 안 되는 파일", ["SE-5"], {
    baseline_random_path: { status: baseline.status ?? baseline.errorCode, body_bytes: baseline.bodyBytes },
    paths: rows,
    note: "응답 본문은 저장하지 않았다. 모든 경로에 200을 주는 사이트(SPA)를 가리려고 임의 경로 응답과 비교했다.",
  });
  // 기준선이 200이나 4xx가 아니면(리다이렉트, 연결 실패) 비교가 성립하지 않는다. "노출 없음"으로 말하지 않는다.
  const comparable = baseline.status !== undefined && (baseline.status < 300 || (baseline.status >= 400 && baseline.status < 500));
  if (!comparable) {
    return resultOf("se-5-exposure", "노출 파일 확인", ["SE-5"], false, Date.now() - started, baseline.status ?? "network-error",
      undefined, "임의 경로 응답이 리다이렉트나 오류라 판정할 수 없다. SITE_URL에 최종 주소를 넣는다");
  }
  return resultOf("se-5-exposure", "노출 파일 확인", ["SE-5"], exposed === 0, Date.now() - started, 200,
    `${EXPOSURE_PATHS.length}개 경로 중 노출 의심 ${exposed}개, 임의 경로 응답 ${baseline.status ?? baseline.errorCode}`);
}

// SB-7 구조 분석. 샘플 파일은 배열을 20개까지만 남기므로, 개수·필드 구성은 자르기 전 전체 응답에서 계산해 따로 남긴다.
const REGION_NAME = /^[a-z]{2}-[a-z]+-\d$/;
const REGION_TOKEN = /\b[a-z]{2}-[a-z]+-\d\b/;
const STATUSPAGE_STANDARD_PATHS = ["status.json", "incidents/unresolved.json", "scheduled-maintenances/upcoming.json"];

function countBy(values: Array<string | undefined>): Record<string, number> {
  return values.reduce<Record<string, number>>((acc, v) => {
    const key = v ?? "(없음)";
    return { ...acc, [key]: (acc[key] ?? 0) + 1 };
  }, {});
}

function keysOf(rows: unknown[]): string[] {
  return [...new Set(rows.flatMap((r) => (r !== null && typeof r === "object" ? Object.keys(r) : [])))];
}

async function statusOnly(url: string): Promise<number | string> {
  try {
    const response = await fetch(url, { headers: { "User-Agent": "stackmooa-stage0-probe" }, signal: AbortSignal.timeout(15_000) });
    await response.arrayBuffer();
    return response.status;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code ?? "network-error";
  }
}

function describeSupabaseStatus() {
  const components = asArray(field(getRaw(GROUP, "sb-7-supabase-status-components"), "components"));
  const names = components.map((c) => str(field(c, "name")) ?? "");
  const regionNames = names.filter((n) => REGION_NAME.test(n));
  const componentFields = keysOf(components);
  const incidents = asArray(field(getRaw(GROUP, "sb-7-supabase-status-incidents"), "incidents"));
  const createdAt = incidents.map((i) => str(field(i, "created_at"))).filter((v): v is string => v !== undefined).sort();
  const bodiesOf = (i: unknown): string[] => asArray(field(i, "incident_updates")).map((u) => str(field(u, "body")) ?? "");
  return {
    components: {
      count: components.length,
      unique_names: new Set(names).size,
      region_like_entries: regionNames.length,
      region_like_unique: new Set(regionNames).size,
      non_region_names: [...new Set(names.filter((n) => !REGION_NAME.test(n)))],
      fields: componentFields,
      has_group_fields: componentFields.some((k) => k === "group_id" || k === "group" || k === "components"),
      statuses: countBy(components.map((c) => str(field(c, "status")))),
    },
    incidents: {
      count: incidents.length,
      fields: keysOf(incidents),
      has_components_field: keysOf(incidents).includes("components"),
      impact: countBy(incidents.map((i) => str(field(i, "impact")))),
      status: countBy(incidents.map((i) => str(field(i, "status")))),
      created_at_range: createdAt.length > 0 ? [createdAt[0], createdAt[createdAt.length - 1]] : null,
      region_token_in_name: incidents.filter((i) => REGION_TOKEN.test(str(field(i, "name")) ?? "")).length,
      region_token_in_updates: incidents.filter((i) => bodiesOf(i).some((b) => REGION_TOKEN.test(b))).length,
    },
  };
}

async function summarizeStatusPages(): Promise<ProbeResult> {
  const started = Date.now();
  const supabase = describeSupabaseStatus();
  const standardPaths: Record<string, number | string> = {};
  for (const path of STATUSPAGE_STANDARD_PATHS) {
    standardPaths[path] = await statusOnly(`https://status.supabase.com/api/v2/${path}`);
    await sleep(500);
  }
  const vercelComponents = asArray(field(getRaw(GROUP, "a-11-vercel-status-summary"), "components"));
  const vercel = { count: vercelComponents.length, groups: vercelComponents.filter((c) => field(c, "group") === true).length, fields: keysOf(vercelComponents) };
  save("sb-7-status-derived", "상태 페이지 구조 분석(자르기 전 전체 응답 기준)", ["SB-7", "A-11"], {
    note: "샘플 파일은 배열을 20개까지만 남긴다. 아래 개수와 필드 구성은 자르기 전 전체 응답에서 계산했다.",
    supabase_components: supabase.components,
    supabase_incidents: supabase.incidents,
    supabase_statuspage_standard_paths: standardPaths,
    vercel_components: vercel,
  });
  const ok = supabase.components.count !== 0 && supabase.incidents.count !== 0;
  return resultOf("sb-7-status-derived", "상태 페이지 구조 분석", ["SB-7", "A-11"], ok, Date.now() - started, 200,
    `Supabase 컴포넌트 ${supabase.components.count}개(이름 ${supabase.components.unique_names}종, 그룹 필드 ${supabase.components.has_group_fields ? "있음" : "없음"}), `
    + `사고 ${supabase.incidents.count}건(components 필드 ${supabase.incidents.has_components_field ? "있음" : "없음"}), Vercel 컴포넌트 ${vercel.count}개(그룹 ${vercel.groups}개)`);
}

async function main(): Promise<void> {
  loadEnv();
  const siteUrl = optionalEnv("SITE_URL");
  const keyword = optionalEnv("SITE_KEYWORD");
  const target = siteUrl ?? FALLBACK_URL;
  const isFallback = siteUrl === undefined;
  const host = new URL(target).hostname;
  registerEnvIdentifiers();
  console.log(`외부 확인 대상: ${isFallback ? "example.com (SITE_URL 없음, 도구 동작 확인용)" : "<SITE_URL>"}\n`);

  const results: ProbeResult[] = [];
  results.push(...await checkSite(target, keyword, isFallback));
  results.push(await checkDns(host, isFallback));
  if (isFallback) {
    console.log("SKIP SE-5: SITE_URL이 없어 건너뛴다(본인 사이트에만 보낸다).");
  } else {
    results.push(await checkExposure(target));
  }

  // SB-7: 공급자 상태 페이지(공개, 인증 없음). A-11 "공급자 장애 구분"용으로 Vercel도 함께 본다.
  const statusPages: ProbeSpec[] = [
    { file: "sb-7-supabase-status-summary", items: ["SB-7"], label: "Supabase 상태 페이지 summary.json", url: "https://status.supabase.com/api/v2/summary.json" },
    { file: "sb-7-supabase-status-components", items: ["SB-7"], label: "Supabase 컴포넌트·리전 components.json", url: "https://status.supabase.com/api/v2/components.json" },
    { file: "sb-7-supabase-status-incidents", items: ["SB-7", "D-7"], label: "Supabase 지난 사고 incidents.json", url: "https://status.supabase.com/api/v2/incidents.json" },
    { file: "a-11-vercel-status-summary", items: ["A-11"], label: "Vercel 상태 페이지 summary.json", url: "https://www.vercel-status.com/api/v2/summary.json" },
  ];
  for (const spec of statusPages) results.push(await probe(GROUP, spec));
  results.push(await summarizeStatusPages());

  saveSummary(GROUP, results);
  if (!verifySamples(GROUP)) process.exitCode = 3;
}

main().catch((error: unknown) => {
  console.error(`실행 실패: ${redactString(error instanceof Error ? error.message : String(error))}`);
  process.exitCode = 1;
});

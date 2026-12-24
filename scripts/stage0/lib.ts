// 0단계 API 실측 공용 도구.
// 원칙
// - 읽기 전용 GET만 보낸다.
// - 토큰 값은 화면에 출력하지 않고 파일에도 쓰지 않는다.
// - 가리지 않은 원본 응답은 디스크에 쓰지 않고 메모리에만 둔다(다음 호출에 필요한 ID를 꺼낼 때만 쓴다).
// - 디스크에는 민감 정보를 가린 샘플만 docs/stage0/samples/ 에 쓴다.
// 실행: Node 22.18 이상 또는 24 (TypeScript 타입 제거 기능, 외부 의존성 없음)

import { readFileSync, existsSync, mkdirSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO_ROOT = resolve(HERE, "..", "..");
const DEFAULT_SAMPLE_DIR = join(REPO_ROOT, "docs", "stage0", "samples");

/** 샘플 저장 폴더. 자체 시험(selftest)은 STAGE0_SAMPLE_DIR로 임시 폴더를 쓴다. */
export function sampleDir(): string {
  return optionalEnv("STAGE0_SAMPLE_DIR") ?? DEFAULT_SAMPLE_DIR;
}

const LOCAL_HOSTS = new Set(["127.0.0.1", "localhost", "[::1]"]);

/** 자체 시험용 API 주소 바꾸기. 진짜 토큰이 엉뚱한 곳으로 가지 않도록 내 PC 주소만 받는다. */
export function apiBase(defaultBase: string, overrideEnv: string): string {
  const override = optionalEnv(overrideEnv);
  if (!override) return defaultBase;
  if (!LOCAL_HOSTS.has(new URL(override).hostname)) throw new Error(`${overrideEnv}에는 내 PC 주소(127.0.0.1, localhost)만 넣을 수 있다`);
  return override.replace(/\/$/, "");
}

const ENV_FILE = join(REPO_ROOT, ".env.local");
const REQUEST_GAP_MS = 1500; // 공급자 요청 한도보다 훨씬 느리게 보낸다
const SAMPLE_CHAR_LIMIT = 120_000; // 샘플 파일 하나의 최대 크기(문자)
const ARRAY_SAMPLE_LIMIT = 20; // 샘플에 남길 배열 원소 수
const REQUEST_TIMEOUT_MS = 30_000;

// ── 환경 변수 ───────────────────────────────────────────────

/** 저장소 맨 위의 `.env.local`을 읽는다. 이미 설정된 환경 변수가 우선한다. 값은 출력하지 않는다. */
export function loadEnv(): void {
  if (!existsSync(ENV_FILE)) return;
  for (const line of readFileSync(ENV_FILE, "utf8").split(/\r?\n/)) {
    if (line.trimStart().startsWith("#")) continue;
    const [, name, quoted] = /^\s*([A-Z0-9_]+)\s*=\s*(.*?)\s*$/.exec(line) ?? [];
    if (name === undefined || quoted === undefined) continue;
    const value = quoted.replace(/^["']|["']$/g, "");
    if (process.env[name] === undefined && value !== "") process.env[name] = value;
  }
}

export function optionalEnv(name: string): string | undefined {
  const value = process.env[name];
  return value !== undefined && value.trim() !== "" ? value.trim() : undefined;
}

// ── 민감 정보 가리기 ─────────────────────────────────────────

// 여러 사용자가 함께 쓰는 상위 도메인. 이것까지 가리면 응답의 뜻이 사라진다.
const SHARED_SUFFIXES = new Set(["vercel.app", "netlify.app", "github.io", "pages.dev", "workers.dev"]);

const secretValues = new Map<string, string>(); // 원문 → 자리표시

/** 토큰, 프로젝트 ref, 팀 ID, 도메인처럼 응답 곳곳에 나올 값을 등록한다. */
export function registerSecret(value: string | undefined | null, placeholder: string): void {
  if (typeof value !== "string" || value.trim().length < 3 || SHARED_SUFFIXES.has(value)) return;
  if (!secretValues.has(value)) secretValues.set(value, placeholder);
}

/** 도메인과 그 상위 도메인을 등록한다. "example.co.kr"은 세 마디가 상위 도메인이다. */
export function registerHost(host: string, hostPlaceholder: string, apexPlaceholder: string): void {
  registerSecret(host, hostPlaceholder);
  const labels = host.split(".");
  const isCountrySecondLevel = /^(co|or|go|ne|re|pe|ac|com|net|org)$/.test(labels.at(-2) ?? "") && labels.at(-1)?.length === 2;
  const apex = labels.slice(isCountrySecondLevel ? -3 : -2).join(".");
  if (apex !== host) registerSecret(apex, apexPlaceholder);
}

/** `.env.local`에 적힌 식별 값은 어느 스크립트의 응답에 나와도 가린다. */
export function registerEnvIdentifiers(): void {
  registerSecret(optionalEnv("SUPABASE_PROJECT_REF"), "<PROJECT_REF>");
  registerSecret(optionalEnv("VERCEL_TEAM_ID"), "<TEAM_ID>");
  registerSecret(optionalEnv("VERCEL_PROJECT"), "<PROJECT_NAME>");
  const siteUrl = optionalEnv("SITE_URL");
  if (siteUrl) registerHost(new URL(siteUrl).hostname, "<SITE_HOST>", "<SITE_APEX>");
  const triggerUrl = optionalEnv("VERCEL_LOG_TRIGGER_URL");
  if (triggerUrl) registerHost(new URL(triggerUrl).hostname, "<TRIGGER_HOST>", "<TRIGGER_APEX>");
}

export function registeredSecretCount(): number {
  return secretValues.size;
}

const SENSITIVE_KEYS = new RegExp(
  "^(" +
    [
      "e_?mail", "ip", "ip_?address", "client_?ip", "remote_?addr", "x_?real_?ip", "x_?forwarded_?for",
      "cf_?connecting_?ip", "true_?client_?ip", "user_?agent", "referer", "referrer",
      "token", "access_?token", "refresh_?token", "api_?key", "apikey", "anon_?key", "service_?role_?key",
      "secret", "password", "authorization", "cookie", "set_?cookie", "jwt", "phone",
      "username", "github_?commit_?author_?(name|login|email)", "github_?commit_?message",
      "gitlab_?commit_?author_?(name|login|email)", "gitlab_?commit_?message",
      "bitbucket_?commit_?author_?(name|login|email)", "bitbucket_?commit_?message",
      // 최종 사용자를 가리키는 값(Supabase auth_logs 등)
      "user_?id", "actor_?id", "actor_?username", "actor_?name", "actor_?via_?sso", "session_?id", "sub",
      "search", "query_?string", "querystring",
      // Vercel 프로젝트·팀 응답: 배포 훅 주소와 보호 우회 값은 그 자체가 비밀이고, 나머지는 식별 정보다
      "env", "deploy_?hooks", "protection_?bypass", "invite_?code", "avatar", "address", "tax", "slack",
      "(github|gitlab|bitbucket)[a-z_]*", "branch_?alias", "git_?credential_?id", "git_?source",
      "(build|dev|install|ignore)_?command", "root_?directory", "output_?directory", "alias(es)?", "automatic_?aliases", "[a-z_]*sha256",
      "git_?branch", "git_?user", "attribution", "inspector_?url", "deployment_?hostname", "oidc_?token_?claims", "speed_?insights", "web_?analytics",
    ].join("|") +
    ")$",
  "i",
);

/** "request.headers.x_real_ip" 같은 점 표기 키는 마지막 조각으로 판단한다. */
function isSensitiveKey(key: string): boolean {
  if (SENSITIVE_KEYS.test(key)) return true;
  const last = key.split(/[.[\]]/).filter(Boolean).pop() ?? key;
  return SENSITIVE_KEYS.test(last);
}

/** 응답 본문 속 URL·경로의 쿼리 값은 가린다(토큰·이메일이 쿼리에 실리는 경우가 많다). */
function maskQueryValues(value: string): string {
  if (!/^(https?:\/\/|\/)/.test(value) || !value.includes("?")) return value;
  return value.replace(/([?&][^=&#\s]+=)[^&#\s]*/g, "$1<V>");
}

const PATTERNS: Array<[RegExp, string]> = [
  [/eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}/g, "<JWT>"],
  [/\b(sbp|sbp_oauth|sb_secret|sb_publishable|vcp|vci|vca|vcr|vck)_[A-Za-z0-9_-]{10,}/g, "<TOKEN>"],
  [/\b(prj|team|dpl|bld|hook|ecfg|icfg|oac|store|usr)_[A-Za-z0-9]{8,}/g, "<ID>"],
  [/\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/gi, "<UUID>"],
  [/\b[0-9a-f]{40}\b/gi, "<SHA>"],
  [/[^\s"'/\\]+\.vercel\.app\b/gi, "<VERCEL_APP_HOST>"],
  [/\b[a-z0-9]+\.vercel-dns-\d+\.com\b/gi, "<VERCEL_DNS_HOST>"],
  [/\b[a-z]{20}\.(?:supabase|pooler\.supabase)\.(?:co|com)\b/g, "<SUPABASE_HOST>"],
  [/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "<EMAIL>"],
  [/\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b/g, "<IPV4>"],
  // IPv6: 8묶음 전체 형태이거나 "::" 줄임이 있는 형태만 잡는다(시각 "10:23:45"를 잘못 가리지 않도록)
  [/(?<![0-9a-f:])(?:(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}|(?:[0-9a-f]{1,4}:){1,6}(?::[0-9a-f]{1,4}){1,6}|::(?:[0-9a-f]{1,4}:){0,5}[0-9a-f]{1,4})(?![0-9a-f:])/gi, "<IPV6>"],
];

export function redactString(input: string): string {
  let out = input;
  // 긴 값부터 바꿔야 짧은 값이 긴 값의 일부를 먼저 망가뜨리지 않는다
  const entries = [...secretValues.entries()].sort((a, b) => b[0].length - a[0].length);
  for (const [value, placeholder] of entries) {
    out = out.split(value).join(placeholder);
    const encoded = encodeURIComponent(value);
    if (encoded !== value) out = out.split(encoded).join(placeholder);
  }
  for (const [pattern, placeholder] of PATTERNS) out = out.replace(pattern, placeholder);
  return out;
}

/** 객체 전체를 돌며 가린다. 배열은 앞쪽 ARRAY_SAMPLE_LIMIT개만 남기고 줄인 개수를 적는다. */
export function redact(value: unknown, arrayLimit = ARRAY_SAMPLE_LIMIT): unknown {
  if (typeof value === "string") return redactString(maskQueryValues(value));
  if (typeof value === "number") return secretValues.get(String(value)) ?? value; // 숫자로 오는 저장소 ID 등
  if (Array.isArray(value)) {
    const kept = value.slice(0, arrayLimit).map((inner) => redact(inner, arrayLimit));
    if (value.length > arrayLimit) kept.push(`<${value.length - arrayLimit}개 생략>`);
    return kept;
  }
  if (value !== null && typeof value === "object") {
    const result: Record<string, unknown> = {};
    for (const [key, inner] of Object.entries(value)) {
      const hide = isSensitiveKey(key) && inner !== null && inner !== "" && typeof inner !== "boolean";
      result[redactString(key)] = hide ? "<REDACTED>" : redact(inner, arrayLimit);
    }
    return result;
  }
  return value;
}

// ── 호출과 기록 ─────────────────────────────────────────────

export interface ProbeSpec {
  file: string; // 샘플 파일 이름(확장자 제외)
  items: string[]; // PRD 감시 항목 ID, 또는 "12장", "C-5" 같은 요구사항 ID
  label: string;
  url: string;
  headers?: Record<string, string>;
  note?: string;
  /** "shape": 값 없이 필드 이름과 형식만 저장한다(빌드 로그처럼 무엇이 들어 있을지 모르는 응답용) */
  bodyMode?: "full" | "shape";
  /** 샘플에 넣기 전에 응답을 한 번 더 가공한다(이 응답에만 필요한 가리기) */
  sanitize?: (body: unknown) => unknown;
}

/** 값 대신 필드 이름과 형식만 남긴다. 배열은 원소들의 필드를 합쳐 보여 준다. */
export function describeShape(value: unknown, depth = 0): unknown {
  if (depth > 4) return "…";
  if (Array.isArray(value)) {
    const objects = value.filter((v) => v !== null && typeof v === "object" && !Array.isArray(v));
    if (objects.length === 0) return { array_of: value.length > 0 ? typeof value[0] : "empty", length: value.length };
    const merged: Record<string, unknown[]> = {};
    for (const obj of objects.slice(0, 200)) {
      for (const [key, inner] of Object.entries(obj as Record<string, unknown>)) merged[key] = [...(merged[key] ?? []), inner];
    }
    const fields: Record<string, unknown> = {};
    for (const [key, values] of Object.entries(merged)) {
      if (/protection_?bypass/i.test(key)) { fields[key] = "<REDACTED>"; continue; }
      const nonNull = values.filter((v) => v !== null && v !== undefined);
      const first = nonNull[0];
      fields[redactString(key)] = first !== null && typeof first === "object" ? describeShape(Array.isArray(first) ? first : nonNull, depth + 1) : [...new Set(values.map((v) => (v === null ? "null" : typeof v)))].join("|");
    }
    return { array_of: "object", length: value.length, fields };
  }
  if (value !== null && typeof value === "object") {
    const fields: Record<string, unknown> = {};
    for (const [key, inner] of Object.entries(value as Record<string, unknown>)) {
      // 보호 우회 설정은 비밀 값 자체가 키 이름이라 형식만 남길 때도 안을 들여다보지 않는다
      if (/protection_?bypass/i.test(key)) { fields[key] = "<REDACTED>"; continue; }
      fields[redactString(key)] = inner !== null && typeof inner === "object" ? describeShape(inner, depth + 1) : inner === null ? "null" : typeof inner;
    }
    return fields;
  }
  return value === null ? "null" : typeof value;
}

export interface ProbeResult {
  file: string;
  items: string[];
  label: string;
  endpoint: string; // 가린 주소
  status: number | "network-error" | "skipped";
  ok: boolean;
  ms: number;
  rateLimit: Record<string, string>;
  bodyKind: "json" | "ndjson" | "text" | "empty";
  topLevelKeys?: string[] | undefined;
  arrayLength?: number | undefined;
  error?: string | undefined;
  note?: string | undefined;
}

const rawStore = new Map<string, unknown>(); // 가리지 않은 응답. 디스크에 쓰지 않는다.

/** 앞에서 받은 응답(가리지 않은 것)을 꺼낸다. 다음 호출의 ID를 얻을 때만 쓴다. */
export function getRaw(group: string, file: string): unknown {
  return rawStore.get(`${group}/${file}`) ?? null;
}

export const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

function pickRateLimitHeaders(headers: Headers): Record<string, string> {
  const picked: Record<string, string> = {};
  headers.forEach((value, name) => {
    if (/ratelimit|rate-limit|retry-after/i.test(name)) picked[name] = value;
  });
  return picked;
}

interface ParsedBody {
  bodyKind: ProbeResult["bodyKind"];
  topLevelKeys?: string[];
  arrayLength?: number;
  parsed: unknown; // 메모리용 전체 값
  sample: unknown; // 샘플 파일용(긴 텍스트는 앞부분만)
}

const TEXT_SAMPLE_CHARS = 4000;

function parseBody(text: string): ParsedBody {
  if (text.trim() === "") return { bodyKind: "empty", parsed: null, sample: null };
  try {
    const parsed: unknown = JSON.parse(text);
    if (Array.isArray(parsed)) return { bodyKind: "json", arrayLength: parsed.length, parsed, sample: parsed };
    if (parsed !== null && typeof parsed === "object") return { bodyKind: "json", topLevelKeys: Object.keys(parsed), parsed, sample: parsed };
    return { bodyKind: "json", parsed, sample: parsed };
  } catch {
    const lines = text.split("\n").filter((l) => l.trim() !== "");
    const rows: unknown[] = [];
    for (const line of lines) {
      try {
        rows.push(JSON.parse(line));
      } catch {
        return { bodyKind: "text", parsed: text, sample: text.slice(0, TEXT_SAMPLE_CHARS) };
      }
    }
    return { bodyKind: "ndjson", arrayLength: rows.length, parsed: rows, sample: rows };
  }
}

// 샘플은 바로 쓰지 않고 모아 두었다가 마지막에 한꺼번에 쓴다.
// 응답 하나를 받은 시점에는 그 안의 프로젝트 이름·ID가 아직 '가릴 값'으로 등록되지 않았기 때문이다.
const pendingWrites = new Map<string, () => string>();

function queueSample(group: string, file: string, build: () => unknown): void {
  pendingWrites.set(join(sampleDir(), group, `${file}.json`), () => {
    let text = JSON.stringify(build(), null, 2);
    if (text.length > SAMPLE_CHAR_LIMIT) text = `${text.slice(0, SAMPLE_CHAR_LIMIT)}\n/* 크기 제한으로 잘림 */\n`;
    return text;
  });
}

/** 모아 둔 샘플을 지금까지 등록된 모든 '가릴 값'으로 가려서 쓴다. */
export function flushSamples(): void {
  for (const [path, build] of pendingWrites) writeFile(path, build());
  pendingWrites.clear();
}

function saveSample(group: string, spec: ProbeSpec, status: ProbeResult["status"], headers: Record<string, string>, parsed: unknown, extra?: Record<string, unknown>): void {
  const capturedAt = new Date().toISOString();
  queueSample(group, spec.file, () => ({
    probe: spec.label,
    items: spec.items,
    endpoint: redactString(spec.url),
    status,
    rate_limit_headers: headers,
    captured_at: capturedAt,
    ...extra,
    body: spec.bodyMode === "shape" ? { shape_only: true, shape: describeShape(parsed) } : redact(spec.sanitize ? spec.sanitize(parsed) : parsed),
  }));
}

/** 응답을 가공해 만든 정보(지표 이름 목록 등)를 샘플로 남긴다(쓰기는 flushSamples 때). 직접 고른 값이라 배열을 줄이지 않는다. */
export function saveDerived(group: string, file: string, label: string, items: string[], data: unknown): void {
  const capturedAt = new Date().toISOString();
  queueSample(group, file, () => ({ probe: label, items, captured_at: capturedAt, body: redact(data, Infinity) }));
}

function finish(spec: ProbeSpec, partial: Omit<ProbeResult, "file" | "items" | "label" | "endpoint" | "note">): ProbeResult {
  const result: ProbeResult = { file: spec.file, items: spec.items, label: spec.label, endpoint: redactString(spec.url), note: spec.note, ...partial };
  logResult(result);
  return result;
}

/** GET 한 번. 가린 샘플만 docs/stage0/samples/<group>/ 에 저장한다. */
export async function probe(group: string, spec: ProbeSpec): Promise<ProbeResult> {
  const started = Date.now();
  try {
    const response = await fetch(spec.url, {
      method: "GET",
      headers: { "User-Agent": "stackmooa-stage0-probe", Accept: "application/json", ...spec.headers },
      signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
    });
    const text = await response.text();
    const ms = Date.now() - started;
    const body = parseBody(text);
    const rateLimit = pickRateLimitHeaders(response.headers);
    rawStore.set(`${group}/${spec.file}`, body.parsed);
    saveSample(group, spec, response.status, rateLimit, body.sample);
    await sleep(REQUEST_GAP_MS);
    return finish(spec, {
      status: response.status,
      ok: response.ok,
      ms,
      rateLimit,
      bodyKind: body.bodyKind,
      topLevelKeys: body.topLevelKeys,
      arrayLength: body.arrayLength,
      error: response.ok ? undefined : redactString(text).slice(0, 300),
    });
  } catch (error) {
    return finish(spec, {
      status: "network-error", ok: false, ms: Date.now() - started, rateLimit: {}, bodyKind: "empty",
      error: redactString(error instanceof Error ? error.message : String(error)),
    });
  }
}

/**
 * 스트리밍 응답(NDJSON 등)을 정해진 시간만 읽고 끊는다. Vercel 런타임 로그용.
 * onOpen: 응답이 열린 직후 한 번 부른다(예: 로그 한 줄이 생기도록 내 사이트에 요청 한 번).
 */
export async function probeStream(group: string, spec: ProbeSpec, readForMs: number, onOpen?: () => void): Promise<ProbeResult> {
  const started = Date.now();
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), readForMs);
  let text = "";
  let status: number | "network-error" = "network-error";
  let rateLimit: Record<string, string> = {};
  let ok = false;
  try {
    const response = await fetch(spec.url, {
      method: "GET",
      headers: { "User-Agent": "stackmooa-stage0-probe", ...spec.headers },
      signal: controller.signal,
    });
    status = response.status;
    ok = response.ok;
    rateLimit = pickRateLimitHeaders(response.headers);
    if (response.ok && onOpen) onOpen();
    if (response.body) {
      const decoder = new TextDecoder();
      const reader = response.body.getReader();
      try {
        for (;;) {
          const { done, value } = await reader.read();
          if (done) break;
          text += decoder.decode(value, { stream: true });
        }
      } catch {
        // 정해진 시간이 지나 끊은 것. 받은 데까지만 쓴다.
      }
    }
  } catch (error) {
    if (status === "network-error") {
      clearTimeout(timer);
      return finish(spec, {
        status, ok: false, ms: Date.now() - started, rateLimit, bodyKind: "empty",
        error: redactString(error instanceof Error ? error.message : String(error)),
      });
    }
  } finally {
    clearTimeout(timer);
  }
  // 시간이 지나 끊으면 마지막 줄이 중간에 잘릴 수 있다. 잘린 줄 하나 때문에 전체를 못 읽지 않도록 버린다.
  const completeText = controller.signal.aborted ? text.slice(0, text.lastIndexOf("\n") + 1) : text;
  const body = parseBody(completeText);
  rawStore.set(`${group}/${spec.file}`, body.parsed);
  saveSample(group, spec, status, rateLimit, body.sample, { read_for_ms: readForMs });
  await sleep(REQUEST_GAP_MS);
  return finish(spec, {
    status, ok, ms: Date.now() - started, rateLimit, bodyKind: body.bodyKind, arrayLength: body.arrayLength,
    error: ok ? undefined : redactString(text).slice(0, 300),
  });
}

/** 호출하지 않은 항목도 이유와 함께 결과표에 남긴다. */
export function skipped(spec: ProbeSpec, reason: string): ProbeResult {
  return finish(spec, { status: "skipped", ok: false, ms: 0, rateLimit: {}, bodyKind: "empty", error: reason });
}

function logResult(r: ProbeResult): void {
  const mark = r.status === "skipped" ? "SKIP" : r.ok ? "OK  " : "FAIL";
  const extra = r.arrayLength !== undefined ? ` rows=${r.arrayLength}` : r.topLevelKeys ? ` keys=${r.topLevelKeys.slice(0, 6).join(",")}` : "";
  console.log(`${mark} ${String(r.status).padEnd(13)} ${String(r.ms).padStart(6)}ms  [${r.items.join(",")}] ${r.label}${extra}`);
  if (!r.ok && r.error) console.log(`       └ ${r.error.replace(/\s+/g, " ").slice(0, 200)}`);
}

export function writeFile(path: string, content: string): void {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content, "utf8");
}

/** 모아 둔 샘플을 쓰고, 결과 요약도 쓴다. 각 스크립트의 마지막에 한 번 부른다. */
export function saveSummary(group: string, results: ProbeResult[]): void {
  flushSamples();
  const body = JSON.stringify({ captured_at: new Date().toISOString(), results }, null, 2);
  writeFile(join(sampleDir(), group, "_summary.json"), redactString(body));
}

/** 저장한 샘플에 등록된 비밀 값이 하나라도 남았는지 검사한다. 값은 출력하지 않고 파일 이름만 알린다. */
export function verifySamples(group: string): boolean {
  const dir = join(sampleDir(), group);
  if (!existsSync(dir)) return true;
  const leaks: string[] = [];
  for (const name of readdirSync(dir)) {
    const content = readFileSync(join(dir, name), "utf8");
    for (const [value, placeholder] of secretValues) {
      if (content.includes(value)) leaks.push(`${name} (${placeholder})`);
    }
    for (const [pattern, placeholder] of PATTERNS) {
      pattern.lastIndex = 0;
      if (pattern.test(content)) leaks.push(`${name} (${placeholder} 형태)`);
      pattern.lastIndex = 0;
    }
  }
  if (leaks.length > 0) {
    console.log(`\n[경고] 가리지 못한 값이 남았다. 이 파일들은 커밋하지 말고 알려 줘: ${[...new Set(leaks)].join(", ")}`);
    return false;
  }
  console.log(`\n샘플 점검: ${group}/ 에 등록된 비밀 값 ${secretValues.size}종과 토큰·이메일·IP 형태가 남아 있지 않다.`);
  return true;
}

export function isoHoursAgo(hours: number): string {
  return new Date(Date.now() - hours * 3_600_000).toISOString();
}

/** 배열/객체에서 안전하게 값을 꺼내는 작은 도우미 */
export function asArray(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

export function field(value: unknown, key: string): unknown {
  return value !== null && typeof value === "object" ? (value as Record<string, unknown>)[key] : undefined;
}

export function str(value: unknown): string | undefined {
  return typeof value === "string" && value !== "" ? value : typeof value === "number" ? String(value) : undefined;
}

// StackMooa 공통 데이터 형식 v1 · 수집 정의(collectors/*.json). 호스트, 메서드, 인증 방법, 파서는 코드에 고정한다.
// src-tauri/src/contracts/collectors.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { ItemId, StatusReason } from "./common.ts";
import type { EventKind } from "./ingest.ts";
import type { Basis } from "./rules.ts";

export type CollectorFile = { schemaVersion: 1; collectors: Collector[] };

/** 코드에 고정한 호스트의 이름. 파일에서 주소를 바꿀 수 없어 토큰이 다른 곳으로 가지 않는다. */
export const HOST_REFS = ["supabase_api", "vercel_api", "supabase_status", "vercel_status", "own_site"] as const;
export type HostRef = (typeof HOST_REFS)[number];

export type ProbeKind = "http" | "dns" | "exposed_files";

/**
 * - logs: Supabase 로그 SQL. {step}은 칸 길이(초)로, 평소 60이고 소급 수집에서는 backfill.stepSec이다. 시간 범위는 요청의 인자로 보낸다.
 * - stream: NDJSON 스트림. 끊기면 바로 다시 연결한다.
 * - probe(own_site): 앱 PC에서 하는 외부 확인
 * - probe(supabase_status): 내 인터넷이 되는지 본다(A-11). 이미 쓰는 공개 상태 페이지로 확인한다.
 */
export type CollectorRequest =
  | {
    kind: "http";
    host: HostRef;
    path: string;
    query?: Record<string, string>;
  }
  | { kind: "logs"; host: "supabase_api"; sql: string; maxSpanSec: number }
  | { kind: "stream"; host: "vercel_api"; path: string }
  | { kind: "probe"; host: "own_site"; probe: ProbeKind }
  | { kind: "probe"; host: "supabase_status"; probe: "control" };

export type CollectorAuth = "supabase_token" | "vercel_token" | "none";

/** first: 첫 화면을 그리는 데 필요, second: 첫 화면 뒤에 채움, demand: 필요할 때만 */
export type Phase = "first" | "second" | "demand";

export type SoonerWhen = { metric: string; dims?: Record<string, string> };

export interface Schedule {
  phase: Phase;
  /** 창이 보일 때의 간격(초). null이면 주기적으로 부르지 않는다. */
  visibleSec: number | null;
  /** 창이 숨겨졌을 때의 간격(초). null이면 주기적으로 부르지 않는다. */
  hiddenSec: number | null;
  /** 이 값이 새로 보이면 차례를 기다리지 않고 곧바로 한 번 읽는다. */
  soonerWhen?: SoonerWhen;
}

export interface Outputs {
  metrics?: string[];
  facts?: string[];
  events?: EventKind[];
  objects?: string[];
  topology?: boolean;
}

/** 다시 켰을 때 메울 수 있는 기간(D-7) */
export interface BackfillDef {
  spanSec: number;
  stepSec: number;
  /** 한 번에 물어볼 길이. 응답 1,000행 한도에 걸리지 않게 나눈다. */
  chunkSec?: number;
  /** 소급할 때만 바꾸는 쿼리 값 */
  query?: Record<string, string>;
}

export type BodyReason = { status: string; field: string; reason: StatusReason };

export type Stability = "stable" | "beta" | "experimental" | "undocumented";

export interface Collector {
  id: string;
  items: ItemId[];
  /** 항목이 아니라 기능을 위한 수집(예: C-3 탐색, A-11 구분) */
  features?: string[];
  auth: CollectorAuth;
  /** 토큰을 만들 때 고르는 권한의 화면 이름 */
  permissions: string[];
  /** registry/budgets.json의 이름. 요청 한도를 함께 쓰는 묶음이다. */
  budget: string;
  request: CollectorRequest;
  schedule: Schedule;
  /** 지표 한 칸의 길이(초). 없으면 60이다. 모름의 기준(10분과 칸 세 개 가운데 긴 것)이 이것을 따른다. */
  stepSec?: number;
  timeoutSec: number;
  /** 한 번 읽을 때 많아야 몇 번 묻는가. 첫 번째도 센다. 1분에 물을 수 있는 횟수(budgets.json)보다 크지 않다. */
  tries: number;
  /** Rust 파서 이름. 파서가 읽는 필드의 위치는 fields에 둔다. */
  parser: string;
  fields?: Record<string, string>;
  outputs: Outputs;
  backfill?: BackfillDef;
  /** HTTP 상태를 "확인 불가"의 이유로 바꾸는 표. 없는 코드는 provider_error다. */
  onStatus?: Record<string, StatusReason>;
  /** 같은 상태 코드라도 응답 본문의 칸이 참이면 이 이유를 쓴다. onStatus보다 먼저 본다(예: Vercel의 403과 invalidToken). */
  onBody?: BodyReason[];
  stability: Stability;
  /** 이 정의가 실제 응답으로 확인됐는지 */
  evidence: Basis;
}

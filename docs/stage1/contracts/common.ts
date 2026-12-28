// StackMooa 공통 데이터 형식 v1 · 기본 조각
// src-tauri/src/contracts/common.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

export const SCHEMA_VERSION = 1;

/** RFC 3339 시각. 항상 UTC(`Z`)로 적고, 화면에서만 현지 시각으로 바꾼다. */
export type IsoTime = string;

export const ITEM_IDS = [
  "IN-1", "IN-2", "IN-3", "AP-4", "DB-5", "DB-6",
  "DB-7", "SB-1", "SB-2", "SB-3", "SB-4", "SB-5",
  "SB-6", "SB-7", "SE-5", "OP-1", "OP-4",
] as const;
export type ItemId = (typeof ITEM_IDS)[number];

export const CHECK_IDS = ["PC-5", "PC-7", "PC-10", "PC-14", "PC-15"] as const;
export type CheckId = (typeof CHECK_IDS)[number];

/** 감시 항목이 아닌 규칙: 감시가 끊김(A-6), Vercel 쪽 장애 가능성(A-11) */
export type SystemId = "A-6" | "A-11";

/** 노드. 예: data_api@r2 */
export type NodeId = string;

/** 연결선. 예: client>data_api@r2 */
export type EdgeId = string;

/** 묶음. 예: supabase@r2 */
export type GroupId = string;

/**
 * 노드, 연결선, 묶음 가운데 하나. `@` 뒤의 r1, r2는 앱이 붙인 짧은 별명이다.
 * 공급자의 프로젝트 ID를 넣지 않아 알림이나 링크로 새지 않는다.
 */
export type TargetId = NodeId | EdgeId | GroupId;

/** 이 항목을 감시할 수 있는가(C-7). 켜짐 / 준비 필요 / 지원 안 됨 / 해당 없음 */
export const CAPABILITIES = ["on", "needs_setup", "unsupported", "not_applicable"] as const;
export type Capability = (typeof CAPABILITIES)[number];

/** 이번에 값을 읽었는가. 못 읽으면 "확인 불가" */
export const READINGS = ["ok", "unavailable"] as const;
export type Reading = (typeof READINGS)[number];

/** 규칙이 내린 판단. 이상 없음 / 문제 있음 / 판단 불가 / 배우는 중 / 확인 불가 / 해당 없음 */
export const VERDICTS = ["clear", "firing", "insufficient", "learning", "unavailable", "not_applicable"] as const;
export type Verdict = (typeof VERDICTS)[number];

/** 정보 / 주의 / 위험 (A-5) */
export const SEVERITIES = ["info", "warning", "critical"] as const;
export type Severity = (typeof SEVERITIES)[number];

/** 확인됨 / 의심 */
export const CONFIDENCES = ["confirmed", "suspected"] as const;
export type Confidence = (typeof CONFIDENCES)[number];

/** 지금 벌어진 일(사고)인가, 미리 챙길 일(예방)인가. 홈의 "지금 괜찮아?" 답이 달라진다. */
export const NATURES = ["incident", "preventive"] as const;
export type Nature = (typeof NATURES)[number];

/**
 * "확인 불가"·"판단 불가"·"해당 없음"에는 반드시 이유가 붙는다.
 * no_new_data: 수집이 조용히 멈춰 새 값이 오지 않음(1-4).
 * requests_stopped: 요청이 갑자기 끊김. no_rule: 실패는 보이는데 판단할 규칙이 없음. rule_off: 사용자가 규칙을 끔.
 * no_domain: 확인할 도메인이 없음.
 * not_built: 이 버전에는 그것을 읽는 부분이 아직 없음. 기다려도 오지 않으므로 "모으고 있다"고 하지 않는다. capability는 unsupported다.
 * not_connected: 사용자가 연결을 끊었거나 아직 잇지 않음. 아무도 읽지 않으므로 "읽기 시작했다"거나 "다시 읽는다"고 하지 않는다.
 * site_blocks_probe: 로그인 벽이나 봇 차단에 막혀 사이트가 열리는지 알 수 없음(10-3).
 */
export const STATUS_REASONS = [
  "missing_permission", "token_expired", "token_invalid", "rate_limited", "quota_exceeded", "provider_error",
  "timeout", "network_down", "format_changed", "blocked_on_the_way", "app_was_off", "pc_sleep",
  "retention_expired", "stream_gap", "log_line_limit", "no_new_data", "low_traffic", "warming_up",
  "no_history", "learning_baseline", "requests_stopped", "no_rule", "rule_off", "site_blocks_probe",
  "no_domain", "no_functions", "no_edge_functions", "plan_not_free", "plan_free", "plan_unknown",
  "no_recent_deploy", "not_checked_yet", "not_connected", "not_built",
] as const;
export type StatusReason = (typeof STATUS_REASONS)[number];

/**
 * 문장에 넣는 값.
 * text: 밖에서 온 글자(테이블 이름, 로그 조각). 화면은 이스케이프하고, 밖으로 보낼 때는 가린다.
 * percent: 0.042 → 4.2%. times: 2.4 → 2.4배. duration: 초 단위 길이.
 * message: 문장 속의 문장. 예: 알림을 닫았어요: "{title}". node: 화면에서 노드 이름으로 바꾼다.
 * term: 정해진 값의 이름. locales의 `term.<value>`로 바꾼다(예: timeout → 응답 없음).
 */
export type MessageParam =
  | { type: "text"; value: string }
  | { type: "count"; value: number }
  | { type: "percent"; value: number }
  | { type: "times"; value: number }
  | { type: "ms"; value: number }
  | { type: "bytes"; value: number }
  | { type: "days"; value: number }
  | { type: "duration"; value: number }
  | { type: "time"; value: IsoTime }
  | { type: "message"; value: Message }
  | { type: "node"; value: NodeId }
  | { type: "term"; value: string };

/** 데이터에는 완성된 문장을 넣지 않는다. 번역 키와 값만 넣고, 화면과 알림이 locales/*.json으로 문장을 만든다. */
export interface Message {
  /** locales/ko.json과 en.json에 모두 있어야 한다. */
  key: string;
  params?: Record<string, MessageParam>;
}

/** 이름표. 앱이 정한 이름은 번역 키로, 사용자의 이름(프로젝트 이름 등)은 글자로 넣는다. */
export type Label = { key: string } | { text: string };

/** "공식 문서 열기"가 여는 주소. 공급자의 문서와 상태 페이지, Postgres 문서만 쓴다. */
export type DocLink = { labelKey: string; url: string };

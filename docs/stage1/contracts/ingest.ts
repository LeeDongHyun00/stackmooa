// StackMooa 공통 데이터 형식 v1 · 수집기가 내보내는 것. 실제 수집기와 데모 수집기는 모두 IngestBatch만 내보낸다.
// src-tauri/src/contracts/ingest.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, ItemId, NodeId, EdgeId, GroupId, TargetId, Capability, Reading, Severity, Confidence, StatusReason, Message, Label } from "./common.ts";

/** demo로 들어온 자료는 저장, 알림, AI 요청으로 나가지 않는다(DM-4). */
export type SourceKind = "live" | "demo";

export interface IngestSource {
  kind: SourceKind;
  /** 수집 정의 ID (collectors/*.json) 또는 시나리오 ID */
  collector: string;
}

export interface IngestBatch {
  schemaVersion: 1;
  source: IngestSource;
  sentAt: IsoTime;
  items: IngestItem[];
}

export type IngestItem = TopologyUpdate | MetricSeries | MonitorEvent | FactUpdate | ObjectSet | CoverageUpdate;

/** v0.2에서 nginx, 서버 등이 늘어난다. 화면은 모르는 종류를 기본 노드로 그린다. */
export const NODE_KINDS = [
  "client", "vercel.site", "vercel.functions", "supabase.data_api", "supabase.auth", "supabase.storage",
  "supabase.realtime", "supabase.edge_functions", "supabase.database",
] as const;
export type NodeKind = (typeof NODE_KINDS)[number];

export type Provider = "supabase" | "vercel";

export type FlowGroup = { id: GroupId; provider: Provider; label: Label; region?: string };

/** 함수가 없는 Vercel 프로젝트는 functions 노드가 absent다. absent 노드는 그리지 않고 권한 점검에 "해당 없음"으로 남긴다. */
export type Presence = "present" | "absent" | "unknown";

export interface FlowNode {
  id: NodeId;
  kind: NodeKind;
  groupId: GroupId | null;
  label: Label;
  presence: Presence;
}

/** observed: 로그나 응답으로 본 길(실선). assumed: 구성으로 짐작한 길(점선) */
export type EdgeEvidence = "observed" | "assumed";

export type FlowEdge = { id: EdgeId; from: NodeId; to: NodeId; evidence: EdgeEvidence };

export interface TopologyUpdate {
  type: "topology";
  groups: FlowGroup[];
  nodes: FlowNode[];
  edges: FlowEdge[];
}

/** estimated: 보정하거나 짐작한 값. 화면에 "추정"을 붙인다. */
export type Quality = "measured" | "estimated";

/**
 * 같은 이름·대상의 값을 시간 순서로 묶은 것. 값이 하나면 길이 1인 배열이다.
 * i번째 값의 시각은 start + i * stepSec이다.
 * count를 꼬리표로 나눠 보낼 때는 꼬리표 없는 합계 계열도 함께 보낸다. 그래야 "0건"과 "못 읽음"이 갈린다.
 */
export interface MetricSeries {
  type: "metric";
  /** registry/vocabulary.json에 등록된 이름만 쓴다. */
  metric: string;
  target: TargetId;
  /** 값을 나누는 꼬리표. 등록된 이름만 쓴다(예: sqlstate, phase). */
  dims?: Record<string, string>;
  start: IsoTime;
  /** 칸의 길이(초). count는 [시각, 시각+stepSec) 동안 센 값이고, gauge는 그 시각에 잰 값이다. */
  stepSec: number;
  /** null은 "이 칸은 값을 모른다"는 뜻이다. 조회에 성공했는데 기록이 없으면 0이다. 둘을 섞지 않는다. */
  values: (number | null)[];
  quality: Quality;
}

/** database.schema_changed와 settings.changed는 자리만 있다. 수집은 v0.2에서 한다(10-10). */
export const EVENT_KINDS = [
  "deployment.live", "deployment.pending", "deployment.failed", "function.deployed", "project.status_changed", "provider.incident",
  "monitor.gap", "stream.gap", "database.schema_changed", "settings.changed",
] as const;
export type EventKind = (typeof EVENT_KINDS)[number];

export interface MonitorEvent {
  type: "event";
  /**
   * `${kind}:${sourceId}`. 같은 이벤트가 두 번 쌓이지 않게 한다.
   * deployment.live와 function.deployed는 `${kind}:${sourceId}@${연결된 시각(유닉스 초)}`다. 같은 배포가 다시 연결되면(되돌리기) 새 이벤트다.
   */
  id: string;
  kind: EventKind;
  /** 출처의 ID(배포 ID 등). 공급자 ID는 저장하기 전에 해시로 바꾼다. */
  sourceId: string;
  at: IsoTime;
  /** 끝나지 않았으면 null, 한순간의 일이면 at과 같다. */
  endAt: IsoTime | null;
  target: TargetId;
  itemId: ItemId | null;
  severity: Severity;
  confidence: Confidence;
  message: Message;
}

/** 글자, 숫자, 참·거짓 가운데 하나 */
export type Scalar = boolean | number | string;

export interface FactUpdate {
  type: "fact";
  /** registry/vocabulary.json에 등록된 이름만 쓴다(예: supabase.plan). */
  fact: string;
  target: TargetId;
  value: Scalar | null;
  at: IsoTime;
  /** 운영 도메인이 아닌 도메인의 값이면 그 이름. 규칙은 이 칸이 없는 것(운영 도메인)만 읽는다. */
  domain?: string;
}

export type ObjectLevel = "ERROR" | "WARN" | "INFO";

export interface InventoryObject {
  /** 앱이 직접 만든 대상 키. 같은 대상은 다음 조회에서도 같은 키가 나와야 한다(06-open-questions.md 3장). */
  key: string;
  /** 묶는 단위. Advisors는 점검 이름(lint name)이다(A-13). */
  groupKey: string;
  level: ObjectLevel;
  /** 화면에 보일 이름(예: public.orders) */
  label: string;
  attrs?: Record<string, string>;
}

export interface ObjectSet {
  type: "objects";
  /** registry/vocabulary.json에 등록된 이름만 쓴다(예: advisor.security). */
  set: string;
  target: TargetId;
  asOf: IsoTime;
  /** true면 목록에 없는 대상은 사라진 것으로 본다. 일부만 읽었으면 false로 두어 잘못 정리하지 않는다. */
  complete: boolean;
  objects: InventoryObject[];
}

export interface CoverageUpdate {
  type: "coverage";
  itemId: ItemId;
  target: TargetId;
  capability: Capability;
  /** capability가 on일 때만 뜻이 있다. 그 밖에는 null */
  reading: Reading | null;
  /** 켜져 있고 잘 읽었으면 null. 그 밖에는 꼭 채운다. */
  reason: StatusReason | null;
  /** 빠진 토큰 권한의 화면 이름(예: Organization settings) */
  missingPermissions?: string[];
  lastSuccessAt: IsoTime | null;
  lastAttemptAt: IsoTime | null;
  /**
   * 이때까지 새로 읽지 못하면 저절로 "확인 불가"(no_new_data)가 된다. 실제 수집기는 읽을 때마다
   * "성공한 시각 + 10분과 수집 간격 세 배 가운데 긴 것"을 적는다. 다시 읽지 않는 자료(데모)만 null이다.
   */
  staleAfter: IsoTime | null;
}

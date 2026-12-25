//! 화면이 받는 것. 엔진이 `IngestBatch`를 저장하고 규칙을 돌린 뒤 만드는 결과다.
//! 화면은 이 형식만 알고, 공급자 API의 모양은 모른다.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SchemaVersion;
use super::common::{
    Capability, Confidence, DocLink, EdgeId, IsoTime, ItemId, Label, Message, MessageParam, Nature, Reading, Severity, StatusReason, TargetId, Verdict,
};
use super::ingest::{EventKind, FlowEdge, FlowGroup, FlowNode, ObjectLevel, Quality, SourceKind};
use super::rules::SourceId;

// ── 문제 하나 (홈의 문장, 카드, 알림, 타임라인, AI 요청이 모두 이것에서 나온다) ───────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceCompare {
    pub label: Message,
    pub value: MessageParam,
    pub window_sec: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub label: Message,
    pub value: MessageParam,
    /// 몇 초 동안의 값인가. 구간이 없는 값(남은 날, 대상 수, 상태)은 null이다. 비율과 건수에 빠지면 형식 검사가 실패한다.
    pub window_sec: Option<u32>,
    /// 비교할 값. 예: "배포 전 0.3%"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub compare: Option<EvidenceCompare>,
    /// 누르면 추세를 보여 줄 지표
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target: Option<TargetId>,
}

/// 의도했어요 / 아니요 / 잘 모르겠어요 (A-14)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Intended,
    NotIntended,
    Unsure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuestionSubject {
    /// InventoryObject.key와 같다. 답은 이 키로 기억한다.
    pub key: String,
    pub label: String,
    pub answer: Option<Answer>,
    pub answered_at: Option<IsoTime>,
}

/// group: 남은 대상 전체에 한 번에 답할 수 있다(WARN). each: 하나씩만 답한다(ERROR).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuestionMode {
    Group,
    Each,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntentQuestion {
    pub mode: QuestionMode,
    pub prompt: Message,
    pub subjects: Vec<QuestionSubject>,
}

/// open: 진행 중, resolved: 정상화됨, accepted: 모두 "의도했어요"라고 답해 접어 둠(resolvedAt은 접은 때)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    Open,
    Resolved,
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Finding {
    /// 규칙 ID + 대상 + 묶음 키. 같은 문제가 이어지는 동안 바뀌지 않는다.
    pub id: String,
    pub rule_id: String,
    pub source: SourceId,
    pub nature: Nature,
    /// 지금의 등급. 끝난 문제는 닫히기 직전의 등급이다.
    pub severity: Severity,
    /// 열려 있는 동안 가장 높았던 등급. 타임라인은 이것으로 그린다.
    pub peak_severity: Severity,
    pub confidence: Confidence,
    pub status: FindingStatus,
    /// 흐름도에서 강조할 곳. 첫 번째가 대표 대상이다.
    #[schemars(length(min = 1))]
    pub targets: Vec<TargetId>,
    /// 무슨 일
    pub title: Message,
    /// 끝났다는 한 문장. 조건이 풀린 것을 확인하고 닫은 문제(resolved)에만 있다.
    /// 대상이 사라져서 닫았거나 접어 둔 문제는 null이다. 정상으로 돌아왔다고 말할 근거가 없기 때문이다.
    pub recovery: Option<Message>,
    /// 영향
    pub impact: Message,
    /// 어떤 숫자를 보고 판단했는지. 비교값은 문제가 열린 순간의 값을 그대로 둔다.
    #[schemars(length(min = 1))]
    pub evidence: Vec<Evidence>,
    /// "공식 문서 열기"
    #[schemars(length(min = 1))]
    pub docs: Vec<DocLink>,
    pub question: Option<IntentQuestion>,
    /// 함께 볼 이벤트 ID(예: 직전 배포)
    pub related_event_ids: Vec<String>,
    pub started_at: IsoTime,
    pub updated_at: IsoTime,
    pub resolved_at: Option<IsoTime>,
    /// 사용자가 접어 둔 때(A-15). 접어 둔 문제는 홈의 문장, 카드, 개수와 알림에서 빠지고 노드 카드와 "접어 둔 일"에 남는다.
    /// 미리 챙길 일이면서 위험이 아닐 때만 접을 수 있고, 등급이 오르면 null로 돌아간다.
    pub folded_at: Option<IsoTime>,
    /// "확인했어요"(9-3). 다시 알리지 않고 홈의 문장에서 경고로 말하지 않는다. 더 나빠지면 null로 돌아간다.
    pub acknowledged_at: Option<IsoTime>,
    /// 이때부터 이 문제가 아직 있는지 확인하지 못하고 있다. 화면은 "지금"이라고 말하지 않고, 재알림도 멈춘다(8-3). 확인하고 있으면 null
    pub unconfirmed_since: Option<IsoTime>,
    /// 닫힌 지 1시간 안에 다시 열린 횟수(9-2). startedAt은 처음 열린 때 그대로다.
    pub reopened: u32,
}

// ── 흐름도 ────────────────────────────────────────────────

/// measured: 잰 값, estimated: 나눠 짐작한 값, unknown: 이 플랜·구성에서는 셀 수 없음
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FlowBasis {
    Measured,
    Estimated,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeFlow {
    pub edge: EdgeId,
    /// windowSec 동안의 분당 요청 수. 0은 "아무도 오지 않았다", null은 "알 수 없다"다. 화면은 둘을 다르게 보인다.
    #[schemars(range(min = 0))]
    pub per_minute: Option<f64>,
    /// 실패(500~599)한 몫. 0~1. 모르면 null이고 0%로 보이지 않는다. 거절한 요청(400~499)은 보통의 답이라 넣지 않는다.
    #[schemars(range(min = 0, max = 1))]
    pub error_ratio: Option<f64>,
    #[schemars(range(min = 0))]
    pub latency_ms: Option<f64>,
    /// 답이 오지 않아 끊긴(504) 몫. errorRatio에 이미 들어 있다. 셀 수 있는 길(사이트 → 함수)에만 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schemars(range(min = 0, max = 1))]
    pub timeout_ratio: Option<f64>,
    /// 위의 값이 몇 초 동안의 것인가. 보통 5분이고, 공급자가 더 긴 칸으로만 주면 그 칸의 길이다.
    pub window_sec: u32,
    /// 선을 실패로 칠할까. 실패가 눈에 띄면서 구간 안에 3건 이상이거나, 값을 준 곳에 벌어진 문제가 있을 때만 참이다.
    /// 거짓인데 실패율이 0보다 크면 몇 건 안 되거나 드문 실패다. 화면은 선을 물들이지 않고 조용한 표시만 한다.
    /// 참인데 실패율이 null이면 "일부가 실패한다"는 것만 알고 얼마나인지는 모른다(사용자 → 사이트).
    pub failing: bool,
    /// 느린가. 도착하는 곳에 `sb-4.slow` 문제가 열려 있고, 이 길의 응답이 아직 그 규칙이 이어진다고 보는 기준(`holdWhen`)을 넘을 때만 참이다. 느리면 점이 천천히 간다. 504는 실패이지 느린 것이 아니다.
    pub slow: bool,
    pub basis: FlowBasis,
    /// 한 번 열어 두고 오래 쓰는 길(실시간). 요청 수를 길에 적지 않으므로 perMinute이 null이어도 "알 수 없다"가 아니다.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub lasting: bool,
}

/// 노드와 연결선에 붙는 상태. unknown은 "확인 불가"다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Ok,
    Info,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetState {
    pub target: TargetId,
    pub health: Health,
    /// 이 대상이 괜찮은지 판단했는가. clear가 아니면 "문제 없어요"라고 말하지 않는다.
    pub verdict: Verdict,
    /// clear와 firing이면 null, 그 밖에는 꼭 채운다.
    pub reason: Option<StatusReason>,
    pub confidence: Confidence,
    /// 노드를 누르면 맨 위에 보이는 한 문장(H-3)
    pub summary: Message,
    pub finding_ids: Vec<String>,
}

// ── 홈 ───────────────────────────────────────────────────

/// calm: 괜찮음, change: 달라진 점 있음, warning, critical, unknown: 판단할 자료가 모자람, starting: 아직 읽는 중
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Calm,
    Change,
    Warning,
    Critical,
    Unknown,
    Starting,
}

/// openedAt: 같은 이름의 문제 가운데 몇 번째인지(9-5). Finding.startedAt과 같다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum HeadlineLink {
    Finding { id: String, opened_at: IsoTime },
    Time { at: IsoTime, target: TargetId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Headline {
    pub tone: Tone,
    pub message: Message,
    /// 덧붙이는 한 문장. 예: "미리 챙길 일이 2개 있어요"
    pub detail: Option<Message>,
    pub link: Option<HeadlineLink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub enum FindingEventKind {
    #[serde(rename = "finding.opened")]
    Opened,
    #[serde(rename = "finding.resolved")]
    Resolved,
}

/// 밖에서 일어난 이벤트이거나, 문제가 열리고 닫힌 일
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged)]
pub enum TimelineKind {
    Event(EventKind),
    Finding(FindingEventKind),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelineEntry {
    pub id: String,
    pub kind: TimelineKind,
    pub at: IsoTime,
    pub end_at: Option<IsoTime>,
    pub target: TargetId,
    pub severity: Severity,
    pub message: Message,
    pub finding_id: Option<String>,
    /// findingId가 있으면 그 문제가 처음 열린 시각. 둘로 지난번의 문제를 찾는다(9-5).
    pub opened_at: Option<IsoTime>,
}

/// partial: 채울 수 없는 곳(unseen)이 남음
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Backfill {
    Running,
    Done,
    Partial,
}

/// 앱이 꺼져 있던 시간과, 지난 기록을 채워 다시 판단한 결과(1-6)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OffGap {
    pub from: IsoTime,
    pub to: IsoTime,
    pub backfill: Backfill,
    /// "꺼져 있는 동안 있었던 일". 이미 끝난 것이라 알림은 보내지 않는다.
    pub findings: Vec<Finding>,
    /// 지난 기록이 없어 되짚지 못한 대상(Vercel 함수, 사이트 접속)
    pub unseen: Vec<TargetId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Discord,
    Slack,
    Os,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrokenChannel {
    pub kind: ChannelKind,
    pub problem: Message,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverageCounts {
    pub on: u32,
    pub unavailable: u32,
    pub needs_setup: u32,
    pub unsupported: u32,
    pub not_applicable: u32,
}

/// 감시 상태(H-4, D-4, C-7)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitorStatus {
    /// 홈의 답에 꼭 필요한 수집 가운데 가장 늦은 것이 성공한 시각
    pub last_checked_at: Option<IsoTime>,
    /// 앱이 꺼져 있던 시간. 사용자가 확인하면 null이 된다.
    pub off_gap: Option<OffGap>,
    /// PC 시계가 서버보다 몇 초 빠른가. 2분 안이면 null. 앱은 서버 시각에 맞춰 판단하고 화면에 알린다.
    pub clock_skew_sec: Option<i32>,
    /// 보낼 수 없게 된 알림 채널. 없으면 빈 배열
    pub broken_channels: Vec<BrokenChannel>,
    /// "평소를 배우는 중"이면 남은 날 수, 다 배웠으면 null
    pub learning_days_left: Option<u32>,
    pub counts: CoverageCounts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HomeSnapshot {
    pub schema_version: SchemaVersion,
    pub mode: SourceKind,
    /// 화면이 "지금"으로 여기는 시각. 화면은 컴퓨터 시계를 직접 보지 않는다.
    pub as_of: IsoTime,
    pub headline: Headline,
    pub groups: Vec<FlowGroup>,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub flows: Vec<EdgeFlow>,
    pub states: Vec<TargetState>,
    pub findings: Vec<Finding>,
    pub timeline: Vec<TimelineEntry>,
    pub monitor: MonitorStatus,
}

// ── 노드 카드(H-3)와 권한 점검(C-7) ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trend {
    pub metric: String,
    pub label: Message,
    pub current: Option<MessageParam>,
    /// current가 몇 초 동안의 값인가. 한순간의 값이면 null
    pub window_sec: Option<u32>,
    pub usual: Option<MessageParam>,
    pub start: IsoTime,
    pub step_sec: u32,
    pub values: Vec<Option<f64>>,
    /// 하루 동안 늘거나 준 양. DB-6의 증가 속도에 쓴다. 24시간 전 값이 없거나 뜻이 없는 지표면 null
    pub per_day: Option<MessageParam>,
    pub quality: Quality,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverageRow {
    pub item_id: ItemId,
    pub target: TargetId,
    pub capability: Capability,
    pub reading: Option<Reading>,
    pub reason: Option<StatusReason>,
    pub missing_permissions: Vec<String>,
    pub last_success_at: Option<IsoTime>,
    /// 이 항목으로 돌린 규칙들의 판단을 하나로 모은 것
    pub verdict: Verdict,
    /// clear와 firing이면 null
    pub verdict_reason: Option<StatusReason>,
}

/// 글자로 된 상태 하나(플랜, 백업 방식, DNS)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardFact {
    pub fact: String,
    pub label: Message,
    /// 아직 모르면 null
    pub value: Option<MessageParam>,
    pub at: Option<IsoTime>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardGroup {
    pub group_key: String,
    pub title: Message,
    pub level: ObjectLevel,
    pub subjects: Vec<String>,
}

/// 목록 하나(Advisors 결과, 노출 파일). 묶음마다 한 줄이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardList {
    pub set: String,
    pub label: Message,
    /// 아직 읽지 못했으면 null. 0건이면 빈 배열이다.
    pub groups: Option<Vec<CardGroup>>,
    pub at: Option<IsoTime>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetDetail {
    pub target: TargetId,
    pub label: Label,
    pub state: TargetState,
    pub trends: Vec<Trend>,
    pub facts: Vec<CardFact>,
    pub lists: Vec<CardList>,
    pub findings: Vec<Finding>,
    pub coverage: Vec<CoverageRow>,
    /// 공급자 대시보드로 가는 링크. 허용한 도메인만
    pub console_url: Option<String>,
    /// 흐름도에 그리지 않는 것을 알리는 문장: 볼 수 없는 연결, 있는지 모르는 까닭, 실시간을 연 횟수
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Message>>")]
    pub notes: Vec<Message>,
}

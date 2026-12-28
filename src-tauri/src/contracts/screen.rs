//! 화면이 받는 것. 엔진이 `IngestBatch`를 저장하고 규칙을 돌린 뒤 만드는 결과다.
//! 화면은 이 형식만 알고, 공급자 API의 모양은 모른다.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SchemaVersion;
use super::common::{
    Capability, Confidence, DocLink, EdgeId, IsoTime, ItemId, Label, Message, MessageParam, Nature, NodeId, Reading, Severity, StatusReason, TargetId, Verdict,
};
use super::ingest::{EventKind, FlowEdge, FlowGroup, FlowNode, ObjectLevel, Provider, Quality, SourceKind};
use super::rules::SourceId;

// ── 문제 하나 (홈의 문장, 카드, 알림, 타임라인, AI 요청이 모두 이것에서 나온다) ───────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Counts {
    pub part: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvidenceCompare {
    pub label: Message,
    pub value: MessageParam,
    pub window_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub counts: Option<Counts>,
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
    /// 요청 가운데의 비율이면 그 건수. 예: "124건 가운데 30건". 비율만 적으면 2건 가운데 1건과 200건 가운데 100건이 같아 보인다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub counts: Option<Counts>,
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
    /// 무엇이 의심인가. 의심(suspected)일 때만 있다. 예: "배포 때문인지는 아직 몰라요". 잰 값은 의심하지 않는다.
    pub doubt: Option<Message>,
    /// 어떤 숫자를 보고 판단했는지. 첫 번째가 이 문제의 숫자다. 첫 문장, 길, 누른 카드가 모두 이것을 말한다.
    /// 비교값은 문제가 열린 순간의 값을 그대로 둔다.
    #[schemars(length(min = 1))]
    pub evidence: Vec<Evidence>,
    /// "공식 문서 열기"
    #[schemars(length(min = 1))]
    pub docs: Vec<DocLink>,
    pub question: Option<IntentQuestion>,
    /// 함께 볼 이벤트 ID(예: 직전 배포)
    pub related_event_ids: Vec<String>,
    /// 앱이 알아챈 때(조건이 처음 참인 것을 본 때). 문제가 시작한 때가 아니다. 화면은 "오후 3:04에 알아챘어요"라고 적는다.
    pub started_at: IsoTime,
    /// 문제가 시작한 때. 자료가 알려 줄 때만 있다. 예: 공급자가 적은 장애의 시작
    pub began_at: Option<IsoTime>,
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

/// 이 길을 물들인 문제의 숫자. Finding의 첫 근거와 같다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadProblem {
    pub finding_id: String,
    pub value: MessageParam,
    pub window_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub counts: Option<Counts>,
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
    /// errorRatio의 건수. errorRatio를 알 때만 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub counts: Option<Counts>,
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
    /// 실패하거나 느린 길에, 그 값을 잰 곳에 열린 문제가 있으면 그 문제의 숫자. 화면은 이 길의 5분 값 대신 이것을 적는다.
    /// 같은 고장을 27%와 24%로 다르게 말하지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub problem: Option<RoadProblem>,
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
    /// One for each provider on the map, in the order of the map
    pub providers: Vec<ProviderCheck>,
}

/// When a provider last answered
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderCheck {
    pub provider: Provider,
    /// Of the values the home screen needs from this provider, the oldest last success. null if one of them was never read, or if none is
    /// read at all. The app's own look at the site is no answer of a provider and doesn't count.
    pub last_checked_at: Option<IsoTime>,
}

/// 한 곳의 지난 1시간. 조용한 날에 무엇을 보고 괜찮다고 하는지 보여 준다. 곳을 더한 합계는 없다. 한 번 누른 것을 여러 번 세게 된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceHour {
    pub place: NodeId,
    pub start: IsoTime,
    pub step_sec: u32,
    /// 칸마다의 요청 수. 읽지 못한 칸은 null이고 0으로 치지 않는다.
    pub requests: Vec<Option<u32>>,
    /// 읽은 칸에서 실패(500~599)한 수. 모르면 null
    pub failures: Option<u32>,
    /// 평소의 분당 요청 수. 평소를 배우는 중이면 null
    #[schemars(range(min = 0))]
    pub usual_per_minute: Option<f64>,
    /// 1시간을 다 읽었고 급증과 급감 규칙의 기준 안일 때만 참이다. 거짓이면 화면은 평소와 견준 말을 하지 않는다.
    pub is_as_usual: bool,
}

/// The last hour of one place whose requests are counted, cell by cell, up to now. A place without counts has none. There is no sum over places.
///
/// A cell is one of four, and nobody may mix them up:
/// - a number, also 0: it was read.
/// - null, and it ends after `readTo`: not yet. If the place stands in `Glance.unread`, it can't be read now.
/// - null, and it ends at `readTo` or before: it was not read, and won't be.
/// - no hour for the place at all: its requests are not counted, or never were so far.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountedHour {
    pub place: NodeId,
    /// The beginning of the first cell. The last cell holds the time the picture was made, or ends with it.
    pub start: IsoTime,
    /// 60: there are 60 cells. 300: 12. 3600, if there is only one value an hour: 2, the last whole hour and the running one.
    pub step_sec: u32,
    pub requests: Vec<Option<u32>>,
    /// As many cells as `requests`. Failures (500 to 599). null where they weren't read together with the requests, also if the requests are known.
    pub failed: Vec<Option<u32>>,
    /// The end of the newest value that was read. It can lie before `start`.
    pub read_to: IsoTime,
    /// 평소의 분당 요청 수. 평소를 배우는 중이면 null
    pub usual_per_minute: Option<f64>,
    /// As in `PlaceHour`. Only then may the screen compare with the usual.
    pub is_as_usual: bool,
}

/// 확인하지 못한 곳 하나와 그 까닭
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreadPlace {
    pub place: NodeId,
    pub reason: StatusReason,
    /// When the place was last read: nothing is known of it since then. null if it was never read, or if nobody can tell.
    pub since: Option<IsoTime>,
}

/// 홈의 문장 옆에 적을 수 있는 것. 여기 없는 것은 화면이 스스로 셈하지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Glance {
    /// 살펴보는 곳(판단하는 규칙이 있는 곳)의 수. fine과 opens를 더한 수와 같을 때만 "모두 이상 없어요"라고 한다.
    pub watched: u32,
    /// 판단을 마쳤고 이상이 없는 곳. "잘 되고 있어요"라고 부를 수 있는 것은 이뿐이다.
    pub fine: Vec<NodeId>,
    /// 열리기는 하지만 들어온 요청의 일부가 뒤에서 실패하는 사이트. "문제 없어요"가 아니라 "열려요"라고만 한다.
    pub opens: Vec<NodeId>,
    pub unread: Vec<UnreadPlace>,
    /// Goes away once the window reads `hours`.
    pub hour: Option<PlaceHour>,
    /// In the order of `nodes`
    pub hours: Vec<CountedHour>,
    /// The place the small ring shows, always one of `hours`: the one the headline speaks of, or else the first of a fixed order. null if there is none.
    pub ring: Option<NodeId>,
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
    pub glance: Glance,
    pub monitor: MonitorStatus,
}

// ── 노드 카드(H-3)와 권한 점검(C-7) ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trend {
    pub metric: String,
    pub label: Message,
    pub current: Option<MessageParam>,
    /// current가 몇 초 동안의 값인가. 한순간의 값이면 null. 이곳에 같은 지표를 말하는 문제가 열려 있으면 current와 windowSec은 그 문제의 것이다.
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

//! 수집기가 내보내는 것. 실제 수집기와 데모 수집기는 모두 `IngestBatch`만 내보낸다.
//! 이 경계가 같아서 3단계 화면을 4단계에서 다시 만들지 않는다.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::common::{Capability, Confidence, EdgeId, GroupId, IsoTime, ItemId, Label, Message, NodeId, Reading, Severity, StatusReason, TargetId};
use super::{SchemaVersion, literal};

literal!(TopologyTag, String, "topology", "\"topology\"");
literal!(MetricTag, String, "metric", "\"metric\"");
literal!(EventTag, String, "event", "\"event\"");
literal!(FactTag, String, "fact", "\"fact\"");
literal!(ObjectsTag, String, "objects", "\"objects\"");
literal!(CoverageTag, String, "coverage", "\"coverage\"");

/// demo로 들어온 자료는 저장, 알림, AI 요청으로 나가지 않는다(DM-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Live,
    Demo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IngestSource {
    pub kind: SourceKind,
    /// 수집 정의 ID (collectors/*.json) 또는 시나리오 ID
    pub collector: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IngestBatch {
    pub schema_version: SchemaVersion,
    pub source: IngestSource,
    pub sent_at: IsoTime,
    pub items: Vec<IngestItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged)]
pub enum IngestItem {
    Topology(TopologyUpdate),
    Metric(MetricSeries),
    Event(MonitorEvent),
    Fact(FactUpdate),
    Objects(ObjectSet),
    Coverage(CoverageUpdate),
}

// ── 흐름도 모양 ───────────────────────────────────────────

/// v0.2에서 nginx, 서버 등이 늘어난다. 화면은 모르는 종류를 기본 노드로 그린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub enum NodeKind {
    #[serde(rename = "client")]
    Client,
    #[serde(rename = "vercel.site")]
    VercelSite,
    #[serde(rename = "vercel.functions")]
    VercelFunctions,
    #[serde(rename = "supabase.data_api")]
    SupabaseDataApi,
    #[serde(rename = "supabase.auth")]
    SupabaseAuth,
    #[serde(rename = "supabase.storage")]
    SupabaseStorage,
    #[serde(rename = "supabase.realtime")]
    SupabaseRealtime,
    #[serde(rename = "supabase.edge_functions")]
    SupabaseEdgeFunctions,
    #[serde(rename = "supabase.database")]
    SupabaseDatabase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Supabase,
    Vercel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowGroup {
    pub id: GroupId,
    pub provider: Provider,
    pub label: Label,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub region: Option<String>,
}

/// present: 있다. absent: 없거나 아직 쓰지 않는다(그리지 않는다). unknown: 권한이나 답이 없어 있는지 알 수 없다(투명한 점선으로 그린다).
/// 무엇이 있고 없음을 정하는지는 registry/roads.json의 decidedBy에 있다. 조용한 것은 없는 것이 아니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Present,
    Absent,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowNode {
    pub id: NodeId,
    pub kind: NodeKind,
    pub group_id: Option<GroupId>,
    pub label: Label,
    pub presence: Presence,
    /// 이곳을 처음 본 때. 요청이 정하는 곳은 첫 요청, 목록이 정하는 곳은 목록에서 처음 읽은 때다. 한 번도 못 봤으면 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_seen_at: Option<IsoTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_seen_at: Option<IsoTime>,
}

/// observed: 로그에서 봤거나, 공급자의 구조상 늘 있는 길. assumed: 길이 정말 있는지 앱이 확신하지 못한다(투명한 점선).
/// 길이 있는지와 숫자를 아는지는 다른 일이다. 숫자를 몰라도 본 길은 observed다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EdgeEvidence {
    Observed,
    Assumed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowEdge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub evidence: EdgeEvidence,
    /// 로그에서 이 길의 요청을 처음과 마지막으로 본 때. 구조로만 아는 길에는 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_seen_at: Option<IsoTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_seen_at: Option<IsoTime>,
}

/// Supabase에 누가 물었는가. 공식 도구가 x-client-info에 남기는 꼬리표로 나눈다.
/// server_page: 서버에서 만드는 화면. unknown: 꼬리표가 없거나 모르는 프로그램. 어느 곳에서 떠나는 길인지는 registry/roads.json에 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Caller {
    Browser,
    Phone,
    ServerPage,
    EdgeFunction,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenPlace {
    pub kind: NodeKind,
    pub first_seen_at: IsoTime,
    pub last_seen_at: IsoTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenCall {
    pub caller: Caller,
    pub to: NodeKind,
    pub first_seen_at: IsoTime,
    pub last_seen_at: IsoTime,
}

/// 수집기 하나가 프로젝트 하나에서 본 것. 지도 전체가 아니라 본 것만 적고, 받는 쪽이 모두 합쳐 지도를 만든다(02-data-format.md 6장).
/// 나눠 오거나, 늦게 오거나, 두 번 오거나, 순서가 바뀌어도 같은 지도가 된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TopologyUpdate {
    #[serde(rename = "type")]
    pub tag: TopologyTag,
    /// 보낸 수집 정의의 ID(collectors/*.json)
    pub collector: String,
    /// 어느 프로젝트의 것인가. 이름과 지역은 아는 수집기만 적는다.
    pub group: SeenGroup,
    /// 공급자에게 물은 때
    pub as_of: IsoTime,
    /// true: 목록을 끝까지 읽었거나, 되짚기로 한 기간(roads.json의 lookBackSec)을 빠짐없이 읽었다.
    /// false면 적힌 것만 믿고, 빠진 것을 없다고 보지 않는다. 실패한 조회는 메시지를 보내지 않는다.
    pub complete: bool,
    /// 앱이 스스로 만든 요청만 있던 곳은 넣지 않는다.
    pub places: Vec<SeenPlace>,
    pub calls: Vec<SeenCall>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenGroup {
    pub id: GroupId,
    pub provider: Provider,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<Label>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub region: Option<String>,
}

// ── 지표 ─────────────────────────────────────────────────

/// estimated: 보정하거나 짐작한 값. 화면에 "추정"을 붙인다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Measured,
    Estimated,
}

/// 같은 이름·대상의 값을 시간 순서로 묶은 것. 값이 하나면 길이 1인 배열이다.
/// i번째 값의 시각은 start + i * stepSec이다.
/// count를 꼬리표로 나눠 보낼 때는 꼬리표 없는 합계 계열도 함께 보낸다. 그래야 "0건"과 "못 읽음"이 갈린다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetricSeries {
    #[serde(rename = "type")]
    pub tag: MetricTag,
    /// registry/vocabulary.json에 등록된 이름만 쓴다.
    pub metric: String,
    pub target: TargetId,
    /// 값을 나누는 꼬리표. 등록된 이름만 쓴다(예: sqlstate, phase).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dims: Option<BTreeMap<String, String>>,
    pub start: IsoTime,
    /// 칸의 길이(초). count는 [시각, 시각+stepSec) 동안 센 값이고, gauge는 그 시각에 잰 값이다.
    #[schemars(range(min = 1))]
    pub step_sec: u32,
    /// null은 "이 칸은 값을 모른다"는 뜻이다. 조회에 성공했는데 기록이 없으면 0이다. 둘을 섞지 않는다.
    #[schemars(length(min = 1))]
    pub values: Vec<Option<f64>>,
    pub quality: Quality,
}

// ── 이벤트 ───────────────────────────────────────────────

/// database.schema_changed와 settings.changed는 자리만 있다. 수집은 v0.2에서 한다(10-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub enum EventKind {
    #[serde(rename = "deployment.live")]
    DeploymentLive,
    #[serde(rename = "deployment.pending")]
    DeploymentPending,
    #[serde(rename = "deployment.failed")]
    DeploymentFailed,
    #[serde(rename = "function.deployed")]
    FunctionDeployed,
    #[serde(rename = "project.status_changed")]
    ProjectStatusChanged,
    #[serde(rename = "provider.incident")]
    ProviderIncident,
    /// 앱이 이곳을 처음 봤다. 없다는 것을 확인한 뒤에 나타났을 때만 보내므로, 처음 되짚는 동안에는 나오지 않는다.
    #[serde(rename = "place.first_seen")]
    PlaceFirstSeen,
    /// 공급자의 온전한 목록에 두 번 이어서 없었다.
    #[serde(rename = "place.gone")]
    PlaceGone,
    #[serde(rename = "monitor.gap")]
    MonitorGap,
    #[serde(rename = "stream.gap")]
    StreamGap,
    #[serde(rename = "database.schema_changed")]
    DatabaseSchemaChanged,
    #[serde(rename = "settings.changed")]
    SettingsChanged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitorEvent {
    #[serde(rename = "type")]
    pub tag: EventTag,
    /// `${kind}:${sourceId}`. 같은 이벤트가 두 번 쌓이지 않게 한다.
    /// deployment.live와 function.deployed는 `${kind}:${sourceId}@${연결된 시각(유닉스 초)}`다. 같은 배포가 다시 연결되면(되돌리기) 새 이벤트다.
    #[schemars(extend("pattern" = r"^[a-z_.]+:.+$"))]
    pub id: String,
    pub kind: EventKind,
    /// 출처의 ID(배포 ID 등). 공급자 ID는 저장하기 전에 해시로 바꾼다. 표에는 event.source_id로 남는다.
    pub source_id: String,
    pub at: IsoTime,
    /// 끝나지 않았으면 null, 한순간의 일이면 at과 같다.
    pub end_at: Option<IsoTime>,
    pub target: TargetId,
    pub item_id: Option<ItemId>,
    pub severity: Severity,
    pub confidence: Confidence,
    pub message: Message,
}

// ── 느리게 바뀌는 사실 ───────────────────────────────────────

/// 글자, 숫자, 참·거짓 가운데 하나
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactUpdate {
    #[serde(rename = "type")]
    pub tag: FactTag,
    /// registry/vocabulary.json에 등록된 이름만 쓴다(예: supabase.plan).
    pub fact: String,
    pub target: TargetId,
    pub value: Option<Scalar>,
    pub at: IsoTime,
    /// 운영 도메인이 아닌 도메인의 값이면 그 이름. 규칙은 이 칸이 없는 것(운영 도메인)만 읽는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub domain: Option<String>,
}

// ── 목록으로 오는 결과 (Advisors 경고, 노출 파일, 공급자 사고) ──────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum ObjectLevel {
    Error,
    Warn,
    Info,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InventoryObject {
    /// 앱이 직접 만든 대상 키. 같은 대상은 다음 조회에서도 같은 키가 나와야 한다(06-open-questions.md 3장).
    pub key: String,
    /// 묶는 단위. Advisors는 점검 이름(lint name)이다(A-13).
    pub group_key: String,
    pub level: ObjectLevel,
    /// 화면에 보일 이름(예: public.orders)
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attrs: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObjectSet {
    #[serde(rename = "type")]
    pub tag: ObjectsTag,
    /// registry/vocabulary.json에 등록된 이름만 쓴다(예: advisor.security).
    pub set: String,
    pub target: TargetId,
    pub as_of: IsoTime,
    /// true면 목록에 없는 대상은 사라진 것으로 본다. 일부만 읽었으면 false로 두어 잘못 정리하지 않는다.
    pub complete: bool,
    pub objects: Vec<InventoryObject>,
}

// ── 감시할 수 있는지, 읽었는지 ────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverageUpdate {
    #[serde(rename = "type")]
    pub tag: CoverageTag,
    pub item_id: ItemId,
    pub target: TargetId,
    pub capability: Capability,
    /// capability가 on일 때만 뜻이 있다. 그 밖에는 null
    pub reading: Option<Reading>,
    /// 켜져 있고 잘 읽었으면 null. 그 밖에는 꼭 채운다.
    pub reason: Option<StatusReason>,
    /// 빠진 토큰 권한의 화면 이름(예: Organization settings)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing_permissions: Option<Vec<String>>,
    pub last_success_at: Option<IsoTime>,
    pub last_attempt_at: Option<IsoTime>,
    /// 이때까지 새로 읽지 못하면 저절로 "확인 불가"(no_new_data)가 된다. 실제 수집기는 읽을 때마다
    /// "성공한 시각 + 10분과 수집 간격 세 배 가운데 긴 것"을 적는다. 다시 읽지 않는 자료(데모)만 null이다.
    pub stale_after: Option<IsoTime>,
}

//! 데모 시나리오 (demo/*.json). ingest에는 실제 수집기와 같은 자료만 들어간다. expected는 규칙 엔진이 내야 할 답이다.
//! 3단계(데모)는 expected를 그대로 화면에 보여 준다. 4단계부터 만든 규칙만큼 엔진의 결과가 expected와 같은지 검사하고, 5단계에 모두 맞춘다.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SchemaVersion;
use super::common::{CheckId, IsoTime, Label, Message, TargetId};
use super::ingest::{FlowEdge, FlowGroup, FlowNode, IngestItem};
use super::life::SignsOfLife;
use super::screen::{CardFact, CardList, CoverageRow, EdgeFlow, Finding, Glance, Headline, MonitorStatus, TargetState, TimelineEntry, Trend};

/// 데모의 서비스. 명령의 serviceId에 이것을 넣는다.
pub const DEMO_SERVICE_ID: &str = "demo";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecordingSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DemoScenario {
    pub schema_version: SchemaVersion,
    pub id: String,
    pub title: Message,
    pub summary: Message,
    /// 이 장면의 서비스 이름. 없으면 데모 가게(`demo.service`)다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub service: Option<Message>,
    /// 보여 주려는 점검. 점검이 아닌 시나리오(정상, 트래픽 급증)는 null
    pub check_id: Option<CheckId>,
    /// 값을 만들 때 쓴 난수 씨앗. 같은 씨앗이면 같은 장면이 나온다(DM-3).
    pub seed: u32,
    /// 재생 길이(ms)
    pub duration_ms: u32,
    /// 재생을 시작하는 가상 시각
    pub start_at: IsoTime,
    /// 녹화용 창 크기. 없으면 창 크기를 바꾸지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recording: Option<RecordingSize>,
    pub steps: Vec<DemoStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DemoExpected {
    pub groups: Vec<FlowGroup>,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub flows: Vec<EdgeFlow>,
    pub monitor: MonitorStatus,
    /// What people did today, as `life_today` answers it. null if the scene tells nothing of it.
    pub life: Option<SignsOfLife>,
    /// 여기부터 timeline까지는 아무것도 누르지 않았을 때의 화면이다.
    pub headline: Headline,
    /// 바뀐 것만이 아니라 이 시점의 전체
    pub states: Vec<TargetState>,
    pub findings: Vec<Finding>,
    pub timeline: Vec<TimelineEntry>,
    pub glance: Glance,
    /// 접거나 "의도했어요"라고 답했을 때의 화면. 누를 것이 없으면 빈 목록
    pub touched: Vec<DemoTouched>,
    /// 돌을 눌렀을 때의 카드
    pub details: Vec<DemoDetail>,
}

/// 이만큼 눌렀을 때의 화면. 누를 수 있는 것의 모든 조합이 하나씩 있다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DemoTouched {
    /// 접은 문제의 ID. 정렬해 적는다.
    pub folded: Vec<String>,
    /// "의도했어요"라고 답한 대상의 키. 정렬해 적는다.
    pub intended: Vec<String>,
    pub headline: Headline,
    pub states: Vec<TargetState>,
    pub findings: Vec<Finding>,
    pub timeline: Vec<TimelineEntry>,
    pub glance: Glance,
}

/// TargetDetail에서 state와 findings를 뺀 것. 둘은 지금 고른 화면에서 가져온다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DemoDetail {
    pub target: TargetId,
    pub label: Label,
    pub trends: Vec<Trend>,
    pub facts: Vec<CardFact>,
    pub lists: Vec<CardList>,
    pub coverage: Vec<CoverageRow>,
    pub console_url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<Message>>")]
    pub notes: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DemoStep {
    /// 재생을 시작한 뒤 지난 시간(ms). 첫 단계는 0이다.
    pub at_ms: u32,
    /// 이 단계의 가상 시각. HomeSnapshot.asOf가 된다.
    pub as_of: IsoTime,
    /// 화면 아래 자막
    pub caption: Message,
    pub ingest: Vec<IngestItem>,
    pub expected: DemoExpected,
}

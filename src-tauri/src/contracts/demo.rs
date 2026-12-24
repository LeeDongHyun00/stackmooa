//! 데모 시나리오 (demo/*.json). ingest에는 실제 수집기와 같은 자료만 들어간다. expected는 규칙 엔진이 내야 할 답이다.
//! 3단계(데모)는 expected를 그대로 화면에 보여 준다. 4단계부터 만든 규칙만큼 엔진의 결과가 expected와 같은지 검사하고, 5단계에 모두 맞춘다.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SchemaVersion;
use super::common::{CheckId, IsoTime, Message};
use super::ingest::IngestItem;
use super::screen::{EdgeFlow, Finding, Headline, TargetState};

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
#[serde(deny_unknown_fields)]
pub struct DemoExpected {
    pub headline: Headline,
    pub flows: Vec<EdgeFlow>,
    /// 바뀐 것만이 아니라 이 시점의 전체
    pub states: Vec<TargetState>,
    pub findings: Vec<Finding>,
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

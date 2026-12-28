//! 화면과 Rust 사이의 명령과 이벤트. 화면은 여기 있는 명령만 부를 수 있다.
//! 네트워크 요청, 파일, 보안 저장소는 모두 Rust가 맡는다(05-security.md 5장).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::common::{IsoTime, Message, StatusReason, TargetId};
use super::demo::RecordingSize;
use super::ingest::Provider;
use super::screen::{ChannelKind, HomeSnapshot};

// ── 오류 ─────────────────────────────────────────────────

/// wrong_provider, project_not_visible: 토큰 바꾸기에서 새 토큰이 다른 공급자의 것이거나, 지금 보는 프로젝트를 볼 수 없음.
/// update_unavailable: 업데이트 서버가 답은 했지만 새 판의 정보나 파일을 받지 못함. 받은 파일의 서명이나 판이 맞지 않을 때도 이것이고 문구만 다르다. 닿지도 못했으면 network_down
/// read_failed: 공급자에게서 읽지 못함. 까닭은 reason에 있다. 다음 차례에 다시 읽는다.
/// storage_corrupt, storage_full, storage_newer: 앱의 DB 파일이 깨짐, 디스크가 가득 참, 더 새 판의 앱이 쓴 파일(11-6)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidInput,
    NotFound,
    SecretStoreUnavailable,
    ProviderRefused,
    ReadFailed,
    NetworkDown,
    RateLimited,
    NotAllowedInDemo,
    Expired,
    Internal,
    WrongProvider,
    ProjectNotVisible,
    StorageCorrupt,
    StorageFull,
    StorageNewer,
    UpdateUnavailable,
}

/// 모든 명령은 실패하면 이 모양을 던진다. 공급자의 오류 본문은 넣지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: Message,
    pub retryable: bool,
    pub reason: Option<StatusReason>,
}

// ── 시작과 설정 ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    Ko,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// system이면 운영체제의 "애니메이션 효과" / "동작 줄이기"를 따른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    System,
    Reduced,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub locale: Locale,
    pub theme: Theme,
    pub motion: Motion,
    pub autostart: bool,
    pub os_notifications: bool,
    /// The small window at the edge of the screen. There is none on macOS yet.
    pub edge_window: bool,
}

/// 바꿀 칸만 적는다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<Locale>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub theme: Option<Theme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub motion: Option<Motion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub autostart: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub os_notifications: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edge_window: Option<bool>,
}

/// 서비스마다 따로 두는 설정(IN-1)
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSettings {
    /// 사이트에 꼭 있어야 하는 글자. 없으면 null
    pub site_keyword: Option<String>,
    /// 운영 도메인 안의 헬스 체크 경로(예: /api/health). "/"로 시작해야 하고 다른 호스트는 받지 않는다. 없으면 null
    pub health_path: Option<String>,
    /// 운영 도메인. null이면 앱이 고른다(03-rules.md 9장).
    pub main_domain: Option<String>,
    /// The table whose saves the ordinary day shows. null: the app chooses one.
    #[serde(default)]
    pub saves_table: Option<String>,
}

/// 바꿀 칸만 적는다. null이면 적어 둔 것을 지운다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceSettingsChange {
    #[serde(default, deserialize_with = "written", skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub site_keyword: Option<Option<String>>,
    #[serde(default, deserialize_with = "written", skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub health_path: Option<Option<String>>,
    #[serde(default, deserialize_with = "written", skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub main_domain: Option<Option<String>>,
    #[serde(default, deserialize_with = "written", skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string | null")]
    pub saves_table: Option<Option<String>>,
}

/// 칸이 없는 것(그대로 둔다)과 null(지운다)을 가른다.
fn written<'de, D: serde::Deserializer<'de>>(field: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(field).map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Macos,
}

/// welcome: 연결이 없음, home: 마지막 상태를 바로 보여 줌
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OpenScreen {
    Welcome,
    Home,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppStart {
    pub version: String,
    pub platform: Platform,
    pub settings: Settings,
    pub open: OpenScreen,
    pub service: Option<ServiceSummary>,
    /// 창을 처음 닫은 뒤 "닫아도 켜져 있어요"를 창 안에서 아직 확인하지 않았으면 참(D-1)
    pub still_open_notice: bool,
}

// ── 연결 (C-1, C-3, C-5, C-7) ───────────────────────────────

/// 공급자의 프로젝트 하나. choiceId는 앱이 붙인 임시 이름이고 공급자 ID가 아니다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectChoice {
    pub choice_id: String,
    pub name: String,
    pub region: Option<String>,
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCheck {
    /// 저장할 때 토큰 대신 쓰는 이름. 토큰은 화면에서 Rust로 한 번만 건너간다. 10분 뒤 지워진다.
    /// ok가 거짓이면 null이다. 쓸 수 없는 토큰은 들고 있지 않는다.
    pub check_id: Option<String>,
    pub provider: Provider,
    /// 프로젝트 목록을 읽었다. 거짓이면 공급자가 토큰을 받지 않은 것이고 까닭은 reason에 있다.
    pub ok: bool,
    pub reason: Option<StatusReason>,
    /// 없다고 공급자가 답한 권한. 토큰을 만드는 화면에 적힌 이름이다.
    /// 조회 하나에 권한이 둘 필요하고 어느 쪽이 없는지 듣지 못하면 둘 다 적는다(Organizations, Organization settings).
    pub missing_permissions: Vec<String>,
    /// 있는지 없는지 알아내지 못한 권한. 없다는 뜻도, 있다는 뜻도 아니다.
    pub unchecked_permissions: Vec<String>,
    /// 이 토큰으로 무언가를 바꿀 수도 있다. Vercel 토큰은 모두 그렇고, Supabase는 범위를 정하지 않은 옛 토큰이 그렇다.
    /// 거짓은 모른다는 뜻이다. 범위를 정한 Supabase 토큰이 읽기만 하는지는 앱이 알 수 없다. 화면은 참을 숨기지 않는다.
    pub can_write: bool,
    pub projects: Vec<ProjectChoice>,
    /// 거짓이면 목록을 끝까지 읽지 못했다. 여기 없는 프로젝트가 더 있을 수 있다.
    pub all_projects: bool,
    /// 토큰의 만료 시각. 공급자가 알려 주지 않으면 null이고, 화면이 사용자에게 고르게 한다.
    pub expires_at: Option<IsoTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Ok,
    Expired,
    Invalid,
}

/// provider: 공급자가 알려 줌, user: 사용자가 고름, unknown: 모름(만료를 미리 알릴 수 없다고 화면에 적는다)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ExpirySource {
    Provider,
    User,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    pub provider: Provider,
    pub status: ConnectionStatus,
    /// 이 연결로 지금 보고 있는 프로젝트의 수
    pub project_count: u32,
    pub created_at: IsoTime,
    pub expires_at: Option<IsoTime>,
    pub expiry_source: ExpirySource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionWhy {
    OnlyOne,
    SimilarName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServiceSuggestion {
    pub vercel: Option<String>,
    pub supabase: Option<String>,
    pub why: SuggestionWhy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServiceCandidates {
    pub vercel: Vec<ProjectChoice>,
    pub supabase: Vec<ProjectChoice>,
    /// 목록을 끝까지 읽지 못한 공급자. 고를 것이 더 있을 수 있다.
    pub incomplete: Vec<Provider>,
    /// 맞는 짝이 꼭 하나일 때만 미리 골라 둔다. 맞는지는 사용자가 정한다. 앱은 짝이 맞는지 확인하지 못한다.
    pub suggestion: Option<ServiceSuggestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ServiceSummary {
    pub id: String,
    pub name: String,
}

/// "확인했어요"와 끈 규칙(A-17)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuleSwitch {
    pub rule_id: String,
    pub title: Message,
    pub off: bool,
    /// 감시가 끊긴 것을 알리는 규칙(A-6)은 거짓이다.
    pub can_turn_off: bool,
}

/// "이 앱이 아직 보지 않는 것"의 한 줄(C-10). 문구는 blind.<id>이고, 사용자가 끈 규칙은 RuleSwitch로 따로 보인다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BlindSpot {
    pub id: String,
    pub text: Message,
    /// 언제 보기 시작하는가. registry/items.json의 until
    pub until: String,
}

/// 문제 하나를 가리킨다. 같은 이름의 문제가 다시 열릴 수 있어 처음 열린 시각을 함께 쓴다(9-5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FindingRef {
    pub service_id: String,
    pub finding_id: String,
    pub opened_at: IsoTime,
}

// ── 알림 채널 (A-1, A-9) ─────────────────────────────────────

/// 사용자가 웹훅 주소를 넣는 채널
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WebhookKind {
    Discord,
    Slack,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct AlertChannel {
    pub id: String,
    pub kind: ChannelKind,
    pub enabled: bool,
    /// 주소가 지워졌을 때처럼 더 보낼 수 없는 이유. 문제가 없으면 null
    pub problem: Option<Message>,
}

// ── AI (L-1, L-2, L-3, L-6, L-7, L-8) ────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum AiProvider {
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "gemini")]
    Gemini,
    #[serde(rename = "openai_compatible")]
    OpenAiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AiSetup {
    pub provider: AiProvider,
    pub model: String,
    /// openai_compatible일 때만 쓴다.
    pub base_url: Option<String>,
    pub has_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MaskKind {
    Email,
    Ip,
    Token,
    Phone,
    UrlQuery,
    PathId,
    ProjectId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MaskCount {
    pub kind: MaskKind,
    pub count: u32,
}

/// 보내기 전에 보여 주는 글. "여기서 AI에게 물어보기"와 "다른 AI에 붙여 넣을 글 복사"가 같은 글을 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AiPreview {
    pub preview_id: String,
    pub text: String,
    /// 무엇을 몇 개 가렸는지
    pub masked: Vec<MaskCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AiChunk {
    Text { text: String },
    Done,
    Failed { error: AppError },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AiRequest {
    pub request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LogSample {
    pub id: u32,
    pub at: IsoTime,
    pub target: TargetId,
    /// 이미 가린 글이다. 화면은 이스케이프해서 글자로만 보여 준다.
    pub line: String,
}

// ── 업데이트 (D-5) ─────────────────────────────────────────

/// 서명을 확인한 업데이트만 여기까지 온다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateInfo {
    pub version: String,
    /// 받아 두었으면 true. 설치는 사용자가 누를 때, 앱을 끝낼 때, 로그인할 때 창 없이 켜져 처음 확인된 때 한다.
    pub ready: bool,
}

/// 받아 둔 판을 배포자가 거둬들여 버렸다. 화면은 "받아 두었어요"를 거둔다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateWithdrawn {
    pub version: String,
}

/// 창을 처음 닫았다. 화면은 다시 열렸을 때 보이도록 안내를 띄워 둔다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StillOpen {}

// ── 홈 화면 ───────────────────────────────────────────────

/// 창으로 가는 홈 화면. 번호는 새 그림마다 늘고, 앱을 켜 둔 동안 되돌아가지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HomeUpdate {
    pub picture: u32,
    pub snapshot: HomeSnapshot,
    /// Some of what was stored could not be read, now or within the last day. It was left out, and everything else was judged.
    pub has_unreadable: bool,
}

// ── What people did today ───────────────────────────────────

/// - saved: a request that put new rows into a table. One request can save many rows, so these are saves and not rows.
/// - changed, removed: a request to change or remove rows. The log doesn't tell whether it met any, so nobody may say that something
///   is gone.
/// - sign_in: name is password, anonymous, passkey, link_or_code or provider. A token that is renewed is no sign-in.
/// - new_account: name is empty, or by_admin. Accounts that begin with a code by SMS can't be told from sign-ins and are missing.
/// - upload: a file. name is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LifeKind {
    Saved,
    Changed,
    Removed,
    SignIn,
    NewAccount,
    Upload,
}

/// So many in the five minutes from `at` on. A step without any is not in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LifeStep {
    pub at: IsoTime,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LifeAct {
    pub kind: LifeKind,
    /// The name of the table. "(other)" stands for names that looked like an id or an address.
    pub name: String,
    /// How many today, as far as it was read (`readTo`). null if none was seen but not all of today is known.
    pub count: Option<u32>,
    /// The last one that was seen in the last thirty days, also if it was before today
    pub last_at: IsoTime,
    /// Everything after `lastAt` was read, as far as `readTo`, so there was no later one. If false, there may be: the PC was off
    /// for longer than a day, the log could not be read, or the list was too long. Then nobody may say that this was the last one.
    pub is_last_known: bool,
    /// Today, or on the day before `lastAt` if none was today, only a server with its own key wrote here, and no person or visitor.
    /// Nobody may call that something people did.
    pub is_by_server: bool,
    pub steps: Vec<LifeStep>,
}

/// What can be said about saving today. Never "0 saved" by itself.
///
/// - seen: `acts` says into which tables.
/// - only_changes: no save through the data API, but rows were changed or removed. `callsFunctions`: functions in the database were
///   called too, and those may have saved something. Then nobody may say that nothing new was saved.
/// - only_functions: which table they write to is not known, nor whether they save anything.
/// - written_elsewhere: rows were written, but not through the data API. By whom is not known: it can be a job.
/// - none_seen: none was seen through the data API. `counterFrom`: since when the counter of the database stood still too.
/// - unknown: the question failed, was not asked yet, or not all of today was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum SavesToday {
    /// `acts` says into which tables.
    Seen,
    /// No save was seen, but rows were changed or removed.
    OnlyChanges { calls_functions: bool },
    /// The code calls functions in the database. Which table they write to is not known, nor whether they save anything. How many calls
    /// there were is not told: one visit makes about a hundred.
    OnlyFunctions,
    /// The counter of the database rose while the log showed nothing that can move it: no act, no call and no refreshed token.
    /// So something was written, but not through the data API. Nobody knows whether it was a person: it can be
    /// a job, or a code for a sign-in that was sent and not used.
    WrittenElsewhere { last_at: IsoTime },
    /// None was seen through the data API. `counterFrom`: since when the counter of the database stood still too. Before that
    /// it may have risen, for example because somebody signed in. null if that isn't known.
    NoneSeen { counter_from: Option<IsoTime> },
    /// The question failed, was not asked yet, or not all of today was read.
    Unknown { reason: StatusReason },
}

/// The table to show
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LifeTable {
    pub name: String,
    /// Chosen by the person (`savesTable` in the settings of the service) and not by the app
    pub is_chosen: bool,
}

/// What people did with the service today. "Today" begins at midnight of this PC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SignsOfLife {
    pub day_start: IsoTime,
    /// Up to when the log was read. null if never
    pub read_to: Option<IsoTime>,
    /// Everything from the beginning of the day to `readTo` was read.
    pub is_whole: bool,
    /// The list was as long as it can be, so some names are missing today.
    pub some_missing: bool,
    pub saves: SavesToday,
    pub acts: Vec<LifeAct>,
    /// null if there is none to choose
    pub table: Option<LifeTable>,
}

// ── 데모 (DM-1 ~ DM-5) ──────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DemoSummary {
    pub id: String,
    pub title: Message,
    pub summary: Message,
    pub duration_ms: u32,
    /// 녹화용 장면이 창에 바라는 크기. 다른 장면은 null
    pub recording: Option<RecordingSize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DemoState {
    /// 시작하거나 멈추거나 다시 재생할 때마다 는다. 더 작은 run의 소식은 늦게 온 옛것이다.
    pub run: u32,
    /// 이 소식과 함께 보일 그림. 같은 번호의 HomeUpdate가 와야 보인다.
    pub picture: u32,
    pub id: String,
    pub title: Message,
    /// 이 장면의 서비스 이름. 없으면 데모 가게(`demo.service`)다.
    pub service: Option<Message>,
    pub duration_ms: u32,
    pub playing: bool,
    pub at_ms: u32,
    pub caption: Message,
    /// 화면이 작아 창을 이 크기로 바꾸지 못했다. 창은 그대로 두었다. 바꿨거나 바랄 크기가 없으면 null
    pub too_small_for: Option<RecordingSize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DemoAction {
    Play,
    Pause,
    Restart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConnectionChanged {
    pub provider: Provider,
    pub status: ConnectionStatus,
}

/// 화면으로 보내는 이벤트. 내용의 타입이 이름을 정하므로 둘이 어긋날 수 없다.
pub trait AppEvent: Serialize + Clone + TS {
    const NAME: &'static str;
}

impl AppEvent for FindingRef {
    const NAME: &'static str = "open-finding";
}

impl AppEvent for UpdateInfo {
    const NAME: &'static str = "update-ready";
}

impl AppEvent for UpdateWithdrawn {
    const NAME: &'static str = "update-withdrawn";
}

impl AppEvent for StillOpen {
    const NAME: &'static str = "still-open";
}

impl AppEvent for ConnectionChanged {
    const NAME: &'static str = "connection-changed";
}

impl AppEvent for DemoState {
    const NAME: &'static str = "demo-state";
}

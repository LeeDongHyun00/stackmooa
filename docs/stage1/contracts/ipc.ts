// StackMooa 공통 데이터 형식 v1 · 화면과 Rust 사이의 명령과 이벤트. 화면은 여기 있는 명령만 부를 수 있다(05-security.md 5장).
// src-tauri/src/contracts/ipc.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, ItemId, NodeId, EdgeId, TargetId, StatusReason, Message } from "./common.ts";
import type { Provider } from "./ingest.ts";
import type { Answer, Finding, TimelineEntry, ChannelKind, HomeSnapshot, Trend, CoverageRow, TargetDetail } from "./screen.ts";
import type { RecordingSize } from "./demo.ts";

/**
 * wrong_provider, project_not_visible: 토큰 바꾸기에서 새 토큰이 다른 공급자의 것이거나, 지금 보는 프로젝트를 볼 수 없음.
 * update_unavailable: 업데이트 서버가 답은 했지만 새 판의 정보나 파일을 받지 못함. 받은 파일의 서명이나 판이 맞지 않을 때도 이것이고 문구만 다르다. 닿지도 못했으면 network_down
 * read_failed: 공급자에게서 읽지 못함. 까닭은 reason에 있다. 다음 차례에 다시 읽는다.
 * storage_corrupt, storage_full, storage_newer: 앱의 DB 파일이 깨짐, 디스크가 가득 참, 더 새 판의 앱이 쓴 파일(11-6)
 */
export const ERROR_CODES = [
  "invalid_input", "not_found", "secret_store_unavailable", "provider_refused", "read_failed", "network_down",
  "rate_limited", "not_allowed_in_demo", "expired", "internal", "wrong_provider", "project_not_visible",
  "storage_corrupt", "storage_full", "storage_newer", "update_unavailable",
] as const;
export type ErrorCode = (typeof ERROR_CODES)[number];

/** 모든 명령은 실패하면 이 모양을 던진다. 공급자의 오류 본문은 넣지 않는다. */
export interface AppError {
  code: ErrorCode;
  message: Message;
  retryable: boolean;
  reason: StatusReason | null;
}

export type Locale = "ko" | "en";

export type Theme = "system" | "light" | "dark";

/** system이면 운영체제의 "애니메이션 효과" / "동작 줄이기"를 따른다. */
export type Motion = "system" | "reduced";

export interface Settings {
  locale: Locale;
  theme: Theme;
  motion: Motion;
  autostart: boolean;
  osNotifications: boolean;
  /** The small window at the edge of the screen. There is none on macOS yet. */
  edgeWindow: boolean;
}

/** 바꿀 칸만 적는다. */
export interface SettingsChange {
  locale?: Locale;
  theme?: Theme;
  motion?: Motion;
  autostart?: boolean;
  osNotifications?: boolean;
  edgeWindow?: boolean;
}

/** 서비스마다 따로 두는 설정(IN-1) */
export interface ServiceSettings {
  /** 사이트에 꼭 있어야 하는 글자. 없으면 null */
  siteKeyword: string | null;
  /** 운영 도메인 안의 헬스 체크 경로(예: /api/health). "/"로 시작해야 하고 다른 호스트는 받지 않는다. 없으면 null */
  healthPath: string | null;
  /** 운영 도메인. null이면 앱이 고른다(03-rules.md 9장). */
  mainDomain: string | null;
  /** The table whose saves the ordinary day shows. null: the app chooses one. */
  savesTable: string | null;
}

/** 바꿀 칸만 적는다. null이면 적어 둔 것을 지운다. */
export interface ServiceSettingsChange {
  siteKeyword?: string | null;
  healthPath?: string | null;
  mainDomain?: string | null;
  savesTable?: string | null;
}

export type Platform = "windows" | "macos";

/** welcome: 연결이 없음, home: 마지막 상태를 바로 보여 줌 */
export type OpenScreen = "welcome" | "home";

export interface AppStart {
  version: string;
  platform: Platform;
  settings: Settings;
  open: OpenScreen;
  service: ServiceSummary | null;
  /** 창을 처음 닫은 뒤 "닫아도 켜져 있어요"를 창 안에서 아직 확인하지 않았으면 참(D-1) */
  stillOpenNotice: boolean;
}

/** 공급자의 프로젝트 하나. choiceId는 앱이 붙인 임시 이름이고 공급자 ID가 아니다. */
export interface ProjectChoice {
  choiceId: string;
  name: string;
  region: string | null;
  paused: boolean;
}

export interface ConnectionCheck {
  /**
   * 저장할 때 토큰 대신 쓰는 이름. 토큰은 화면에서 Rust로 한 번만 건너간다. 10분 뒤 지워진다.
   * ok가 거짓이면 null이다. 쓸 수 없는 토큰은 들고 있지 않는다.
   */
  checkId: string | null;
  provider: Provider;
  /** 프로젝트 목록을 읽었다. 거짓이면 공급자가 토큰을 받지 않은 것이고 까닭은 reason에 있다. */
  ok: boolean;
  reason: StatusReason | null;
  /**
   * 없다고 공급자가 답한 권한. 토큰을 만드는 화면에 적힌 이름이다.
   * 조회 하나에 권한이 둘 필요하고 어느 쪽이 없는지 듣지 못하면 둘 다 적는다(Organizations, Organization settings).
   */
  missingPermissions: string[];
  /** 있는지 없는지 알아내지 못한 권한. 없다는 뜻도, 있다는 뜻도 아니다. */
  uncheckedPermissions: string[];
  /**
   * 이 토큰으로 무언가를 바꿀 수도 있다. Vercel 토큰은 모두 그렇고, Supabase는 범위를 정하지 않은 옛 토큰이 그렇다.
   * 거짓은 모른다는 뜻이다. 범위를 정한 Supabase 토큰이 읽기만 하는지는 앱이 알 수 없다. 화면은 참을 숨기지 않는다.
   */
  canWrite: boolean;
  projects: ProjectChoice[];
  /** 거짓이면 목록을 끝까지 읽지 못했다. 여기 없는 프로젝트가 더 있을 수 있다. */
  allProjects: boolean;
  /** 토큰의 만료 시각. 공급자가 알려 주지 않으면 null이고, 화면이 사용자에게 고르게 한다. */
  expiresAt: IsoTime | null;
}

export type ConnectionStatus = "ok" | "expired" | "invalid";

/** provider: 공급자가 알려 줌, user: 사용자가 고름, unknown: 모름(만료를 미리 알릴 수 없다고 화면에 적는다) */
export type ExpirySource = "provider" | "user" | "unknown";

export interface Connection {
  id: string;
  provider: Provider;
  status: ConnectionStatus;
  /** 이 연결로 지금 보고 있는 프로젝트의 수 */
  projectCount: number;
  createdAt: IsoTime;
  expiresAt: IsoTime | null;
  expirySource: ExpirySource;
}

export type SuggestionWhy = "only_one" | "similar_name";

export type ServiceSuggestion = { vercel: string | null; supabase: string | null; why: SuggestionWhy };

export interface ServiceCandidates {
  vercel: ProjectChoice[];
  supabase: ProjectChoice[];
  /** 목록을 끝까지 읽지 못한 공급자. 고를 것이 더 있을 수 있다. */
  incomplete: Provider[];
  /** 맞는 짝이 꼭 하나일 때만 미리 골라 둔다. 맞는지는 사용자가 정한다. 앱은 짝이 맞는지 확인하지 못한다. */
  suggestion: ServiceSuggestion | null;
}

export type ServiceSummary = { id: string; name: string };

/** "확인했어요"와 끈 규칙(A-17) */
export interface RuleSwitch {
  ruleId: string;
  title: Message;
  off: boolean;
  /** 감시가 끊긴 것을 알리는 규칙(A-6)은 거짓이다. */
  canTurnOff: boolean;
}

/** "이 앱이 아직 보지 않는 것"의 한 줄(C-10). 문구는 blind.<id>이고, 사용자가 끈 규칙은 RuleSwitch로 따로 보인다. */
export interface BlindSpot {
  id: string;
  text: Message;
  /** 언제 보기 시작하는가. registry/items.json의 until */
  until: string;
}

/** 문제 하나를 가리킨다. 같은 이름의 문제가 다시 열릴 수 있어 처음 열린 시각을 함께 쓴다(9-5). */
export type FindingRef = { serviceId: string; findingId: string; openedAt: IsoTime };

/** 사용자가 웹훅 주소를 넣는 채널 */
export type WebhookKind = "discord" | "slack";

export interface AlertChannel {
  id: string;
  kind: ChannelKind;
  enabled: boolean;
  /** 주소가 지워졌을 때처럼 더 보낼 수 없는 이유. 문제가 없으면 null */
  problem: Message | null;
}

export const AI_PROVIDERS = ["openai", "anthropic", "gemini", "openai_compatible"] as const;
export type AiProvider = (typeof AI_PROVIDERS)[number];

export interface AiSetup {
  provider: AiProvider;
  model: string;
  /** openai_compatible일 때만 쓴다. */
  baseUrl: string | null;
  hasKey: boolean;
}

export type MaskKind = "email" | "ip" | "token" | "phone" | "url_query" | "path_id" | "project_id";

export type MaskCount = { kind: MaskKind; count: number };

/** 보내기 전에 보여 주는 글. "여기서 AI에게 물어보기"와 "다른 AI에 붙여 넣을 글 복사"가 같은 글을 쓴다. */
export interface AiPreview {
  previewId: string;
  text: string;
  /** 무엇을 몇 개 가렸는지 */
  masked: MaskCount[];
}

export type AiChunk = { kind: "text"; text: string } | { kind: "done" } | { kind: "failed"; error: AppError };

export type AiRequest = { requestId: string };

export interface LogSample {
  id: number;
  at: IsoTime;
  target: TargetId;
  /** 이미 가린 글이다. 화면은 이스케이프해서 글자로만 보여 준다. */
  line: string;
}

/** 서명을 확인한 업데이트만 여기까지 온다. */
export interface UpdateInfo {
  version: string;
  /** 받아 두었으면 true. 설치는 사용자가 누를 때, 앱을 끝낼 때, 로그인할 때 창 없이 켜져 처음 확인된 때 한다. */
  ready: boolean;
}

/** 받아 둔 판을 배포자가 거둬들여 버렸다. 화면은 "받아 두었어요"를 거둔다. */
export type UpdateWithdrawn = { version: string };

/** 창을 처음 닫았다. 화면은 다시 열렸을 때 보이도록 안내를 띄워 둔다. */
export type StillOpen = Record<symbol, never>;

/** 창으로 가는 홈 화면. 번호는 새 그림마다 늘고, 앱을 켜 둔 동안 되돌아가지 않는다. */
export interface HomeUpdate {
  picture: number;
  snapshot: HomeSnapshot;
  /** Some of what was stored could not be read, now or within the last day. It was left out, and everything else was judged. */
  hasUnreadable: boolean;
}

/**
 * - saved: a request that put new rows into a table. One request can save many rows, so these are saves and not rows.
 * - changed, removed: a request to change or remove rows. The log doesn't tell whether it met any, so nobody may say that something
 *   is gone.
 * - sign_in: name is password, anonymous, passkey, link_or_code or provider. A token that is renewed is no sign-in.
 * - new_account: name is empty, or by_admin. Accounts that begin with a code by SMS can't be told from sign-ins and are missing.
 * - upload: a file. name is empty.
 */
export type LifeKind = "saved" | "changed" | "removed" | "sign_in" | "new_account" | "upload";

/** So many in the five minutes from `at` on. A step without any is not in the list. */
export type LifeStep = { at: IsoTime; count: number };

export interface LifeAct {
  kind: LifeKind;
  /** The name of the table. "(other)" stands for names that looked like an id or an address. */
  name: string;
  /** How many today, as far as it was read (`readTo`). null if none was seen but not all of today is known. */
  count: number | null;
  /** The last one that was seen in the last thirty days, also if it was before today */
  lastAt: IsoTime;
  /**
   * Everything after `lastAt` was read, as far as `readTo`, so there was no later one. If false, there may be: the PC was off
   * for longer than a day, the log could not be read, or the list was too long. Then nobody may say that this was the last one.
   */
  isLastKnown: boolean;
  /**
   * Today, or on the day before `lastAt` if none was today, only a server with its own key wrote here, and no person or visitor.
   * Nobody may call that something people did.
   */
  isByServer: boolean;
  steps: LifeStep[];
}

/**
 * What can be said about saving today. Never "0 saved" by itself.
 *
 * - seen: `acts` says into which tables.
 * - only_changes: no save through the data API, but rows were changed or removed. `callsFunctions`: functions in the database were
 *   called too, and those may have saved something. Then nobody may say that nothing new was saved.
 * - only_functions: which table they write to is not known, nor whether they save anything.
 * - written_elsewhere: rows were written, but not through the data API. By whom is not known: it can be a job.
 * - none_seen: none was seen through the data API. `counterFrom`: since when the counter of the database stood still too.
 * - unknown: the question failed, was not asked yet, or not all of today was read.
 */
export type SavesToday =
  | { kind: "seen" }
  | { kind: "only_changes"; callsFunctions: boolean }
  | { kind: "only_functions" }
  | { kind: "written_elsewhere"; lastAt: IsoTime }
  | { kind: "none_seen"; counterFrom: IsoTime | null }
  | { kind: "unknown"; reason: StatusReason };

/** The table to show */
export interface LifeTable {
  name: string;
  /** Chosen by the person (`savesTable` in the settings of the service) and not by the app */
  isChosen: boolean;
}

/** What people did with the service today. "Today" begins at midnight of this PC. */
export interface SignsOfLife {
  dayStart: IsoTime;
  /** Up to when the log was read. null if never */
  readTo: IsoTime | null;
  /** Everything from the beginning of the day to `readTo` was read. */
  isWhole: boolean;
  /** The list was as long as it can be, so some names are missing today. */
  someMissing: boolean;
  saves: SavesToday;
  acts: LifeAct[];
  /** null if there is none to choose */
  table: LifeTable | null;
}

export interface DemoSummary {
  id: string;
  title: Message;
  summary: Message;
  durationMs: number;
  /** 녹화용 장면이 창에 바라는 크기. 다른 장면은 null */
  recording: RecordingSize | null;
}

export interface DemoState {
  /** 시작하거나 멈추거나 다시 재생할 때마다 는다. 더 작은 run의 소식은 늦게 온 옛것이다. */
  run: number;
  /** 이 소식과 함께 보일 그림. 같은 번호의 HomeUpdate가 와야 보인다. */
  picture: number;
  id: string;
  title: Message;
  /** 이 장면의 서비스 이름. 없으면 데모 가게(`demo.service`)다. */
  service: Message | null;
  durationMs: number;
  playing: boolean;
  atMs: number;
  caption: Message;
  /** 화면이 작아 창을 이 크기로 바꾸지 못했다. 창은 그대로 두었다. 바꿨거나 바랄 크기가 없으면 null */
  tooSmallFor: RecordingSize | null;
}

export type DemoAction = "play" | "pause" | "restart";

export type ConnectionChanged = { provider: Provider; status: ConnectionStatus };

/** @tauri-apps/api의 Channel. 스냅샷과 AI 답변처럼 계속 오는 자료에 쓴다. */
export interface Channel<T> {
  onmessage: (message: T) => void;
}

type None = Record<string, never>;

/** 서비스에 딸리지 않은 명령. 여기 없는 명령은 args에 serviceId나 FindingRef가 있어야 한다(10-2). cross.ts가 검사한다. */
export const GLOBAL_COMMANDS = [
  "app_start", "settings_set", "still_open_seen", "update_check", "update_install", "connection_check",
  "connection_save", "connection_replace", "connection_list", "connection_remove", "service_candidates", "service_create",
  "blind_spot_list", "alert_channel_list", "alert_channel_save", "alert_channel_toggle", "alert_channel_test", "alert_channel_remove",
  "ai_setup_list", "ai_setup_save", "ai_setup_remove", "ai_ask", "ai_cancel", "demo_list",
  "demo_start", "demo_control", "demo_stop", "link_open",
] as const;

interface Command<Args, Result> {
  args: Args;
  result: Result;
}

export interface Commands {
  app_start: Command<None, AppStart>;
  settings_set: Command<{ change: SettingsChange }, Settings>;
  /** 창 안의 "닫아도 켜져 있어요"를 확인했다. 다시 보이지 않는다(D-1). */
  still_open_seen: Command<None, null>;
  update_check: Command<None, UpdateInfo | null>;
  /**
   * 받아 둔 업데이트를 설치하고 다시 켠다.
   * 거절: 받아 둔 것이 없으면(거둬들여 버린 뒤에 눌렀을 때) not_found, 이미 설치하는 중이면 invalid_input.
   */
  update_install: Command<None, null>;
  /**
   * 비밀 값(token, webhookUrl, key)을 받는 명령은 실패해도 그 값을 AppError에 되돌려 담지 않는다.
   * 공급자가 토큰을 받지 않은 것은 실패가 아니라 ok가 거짓인 답이다. 공급자의 답을 듣지 못했으면 실패다:
   * 인터넷이 끊겼으면 network_down, 한도에 걸렸으면 rate_limited, 그 밖에는 read_failed.
   * 보내기 전에 거절: service_role·secret 키와 키가 아닌 글자는 invalid_input, 다른 공급자의 토큰은 wrong_provider.
   */
  connection_check: Command<{ provider: Provider; token: string }, ConnectionCheck>;
  /**
   * expiresAt은 공급자가 알려 주지 않을 때 사용자가 고른 만료일이다. 공급자가 알려 준 것이 있으면 쓰지 않는다.
   * 아무 프로젝트도 보지 않는 같은 공급자의 연결은 새것으로 바뀐다. 보고 있으면 invalid_input이다. connection_replace를 쓴다.
   * 연결을 지운 서비스의 프로젝트가 새 목록에 있으면 앞의 기록에 이어진다.
   */
  connection_save: Command<{ checkId: string; expiresAt: IsoTime | null }, Connection>;
  /**
   * 기록, 설정, "의도했어요" 답을 그대로 두고 토큰만 바꾼다(2-3). 새 토큰을 저장한 뒤 옛 토큰을 지운다.
   * 거절: 공급자가 다르면 wrong_provider, 지금 보는 프로젝트가 새 토큰의 목록에 없으면 project_not_visible,
   * 확인한 지 10분이 지났으면 expired, 토큰이 틀렸으면 provider_refused. 거절하면 옛 토큰을 그대로 쓴다.
   */
  connection_replace: Command<{ connectionId: string; checkId: string; expiresAt: IsoTime | null }, Connection>;
  connection_list: Command<None, Connection[]>;
  /** 토큰을 보안 저장소에서 먼저 지우고 행을 지운다. 서비스와 기록은 남는다. */
  connection_remove: Command<{ connectionId: string }, null>;
  /**
   * 저장한 연결들의 프로젝트. 앱을 다시 켠 뒤에는 공급자에게 다시 묻는다.
   * 한 공급자만 답하지 않으면 다른 쪽은 그대로 주고, 답하지 않은 쪽을 incomplete에 적는다. 모두 답하지 않으면 실패다.
   */
  service_candidates: Command<None, ServiceCandidates>;
  /** vercel과 supabase는 choiceId다. 적어도 하나는 있어야 한다. 서비스가 이미 있으면 invalid_input(connect.one_service)이다. */
  service_create: Command<{ name: string; vercel: string | null; supabase: string | null }, ServiceSummary>;
  /** 이미 있는 서비스에 나머지 공급자의 프로젝트를 더한다. 그 공급자의 프로젝트를 이미 보고 있으면 invalid_input이다. */
  service_add: Command<{ serviceId: string; choiceId: string }, ServiceSummary>;
  /** 서비스의 연결(토큰부터)과 기록을 모두 지운다. 되돌릴 수 없다. 화면이 무엇이 없어지는지 묻고 난 뒤에만 부른다. */
  service_remove: Command<{ serviceId: string }, null>;
  service_settings_get: Command<{ serviceId: string }, ServiceSettings>;
  service_settings_set: Command<{ serviceId: string; change: ServiceSettingsChange }, ServiceSettings>;
  /**
   * registry/items.json의 항목마다 한 줄. 아직 읽지 않은 항목은 reading이 unavailable, reason이 not_checked_yet이다.
   * 연결하지 않은 공급자의 항목은 나오지 않는다.
   */
  coverage_list: Command<{ serviceId: string }, CoverageRow[]>;
  /**
   * 이 항목들에 필요한 권한을 지금 다시 물어본다. 값은 읽지 않으므로 "켜짐"으로 바꾸지 않는다.
   * 공급자가 토큰을 더 받지 않으면 provider_refused이고 연결은 invalid가 된다.
   */
  coverage_recheck: Command<{ serviceId: string; itemIds: ItemId[] }, CoverageRow[]>;
  /** 부르면 저장된 마지막 화면을 바로 보내고, 바뀔 때마다 전체를 다시 보낸다(1초에 한 번까지). */
  home_subscribe: Command<{ serviceId: string; updates: Channel<HomeUpdate> }, null>;
  /**
   * What people did today: saves by table, sign-ins, new accounts, uploads. null if no Supabase project is connected.
   * Names of tables stay on this PC: to an AI they go only after the preview.
   */
  life_today: Command<{ serviceId: string }, SignsOfLife | null>;
  target_detail: Command<{ serviceId: string; target: TargetId }, TargetDetail>;
  /** dims를 주면 그 꼬리표의 값만(예: 경로 하나) 돌려준다. */
  trend: Command<{ serviceId: string; metric: string; target: TargetId; dims: Record<string, string> | null; spanSec: number }, Trend>;
  timeline_list: Command<{ serviceId: string; before: IsoTime | null; limit: number }, TimelineEntry[]>;
  off_gap_seen: Command<{ serviceId: string }, null>;
  node_move: Command<{ serviceId: string; node: NodeId; x: number; y: number }, null>;
  edge_set: Command<{ serviceId: string; from: NodeId; to: NodeId; hidden: boolean }, EdgeId>;
  finding_get: Command<FindingRef, Finding>;
  /**
   * "확인했어요"(A-17). 다시 알리지 않고, 1시간 안에 다시 열린 같은 문제에도 이어진다. 답할 때의 실패율이 10%보다 낮았으면 그 뒤에도 이어진다.
   * 등급이 오르거나 규칙의 worseBy 값이 답할 때의 두 배가 되거나, 실패율이 20%포인트 넘게 오르고 성공한 몫이 절반 아래로 줄면 저절로 풀리고 다시 알린다.
   * 지금 벌어진 일만 받는다. 미리 챙길 일은 finding_fold를 쓴다. 감시가 끊긴 것(A-6)은 invalid_input이다.
   */
  finding_acknowledge: Command<FindingRef & { acknowledged: boolean }, Finding>;
  /** 연결 화면은 서비스를 만들기 전에 이 목록을 보인다. */
  blind_spot_list: Command<None, BlindSpot[]>;
  rule_list: Command<{ serviceId: string }, RuleSwitch[]>;
  /** 끈 규칙은 돌지 않는다. 그 규칙이 보던 노드에는 "문제 없어요"를 붙이지 않고, "보지 않는 것" 목록에 넣는다. A-6 규칙은 invalid_input이다. */
  rule_switch: Command<{ serviceId: string; ruleId: string; off: boolean }, RuleSwitch>;
  /**
   * 미리 챙길 일을 접어 두거나 다시 꺼낸다(A-15). 등급이 오르면 저절로 다시 나온다.
   * 지금 벌어진 일, 위험, 의도를 묻는 문제(intent_answer를 쓴다)는 접을 수 없다. 그때는 invalid_input을 돌려준다.
   */
  finding_fold: Command<FindingRef & { folded: boolean }, Finding>;
  /** answer가 null이면 답을 되돌린다. ERROR 등급은 subjectKeys가 하나일 때만 받는다(A-14). */
  intent_answer: Command<FindingRef & { subjectKeys: string[]; answer: Answer | null }, Finding>;
  log_samples: Command<FindingRef, LogSample[]>;
  alert_channel_list: Command<None, AlertChannel[]>;
  /** 웹훅 주소는 정해진 호스트와 경로 모양만 받는다(05-security.md 6장). */
  alert_channel_save: Command<{ kind: WebhookKind; webhookUrl: string }, AlertChannel>;
  alert_channel_toggle: Command<{ channelId: string; enabled: boolean }, AlertChannel>;
  /** 시험 알림을 보낸다. 데모에서는 not_allowed_in_demo */
  alert_channel_test: Command<{ channelId: string }, AlertChannel>;
  alert_channel_remove: Command<{ channelId: string }, null>;
  ai_setup_list: Command<None, AiSetup[]>;
  /** baseUrl을 처음 넣거나 바꾸면 Rust가 운영체제 확인 창을 띄운 뒤에만 저장한다. */
  ai_setup_save: Command<{ provider: AiProvider; key: string; model: string; baseUrl: string | null }, AiSetup>;
  ai_setup_remove: Command<{ provider: AiProvider }, null>;
  /** 로그는 사용자가 고른 줄만 넣는다(L-7). question도 가리기를 거친다. */
  ai_preview: Command<FindingRef & { question: string | null; logSampleIds: number[] }, AiPreview>;
  /** 미리보기에서 본 글만 보낼 수 있다. 데모에서는 not_allowed_in_demo */
  ai_ask: Command<{ previewId: string; provider: AiProvider; answer: Channel<AiChunk> }, AiRequest>;
  ai_cancel: Command<{ requestId: string }, null>;
  demo_list: Command<None, DemoSummary[]>;
  demo_start: Command<{ scenarioId: string; recording: boolean }, DemoState>;
  demo_control: Command<{ action: DemoAction }, DemoState>;
  demo_stop: Command<None, null>;
  /** 허용 목록(공식 문서, 공급자 대시보드)에 있는 주소만 기본 브라우저로 연다. */
  link_open: Command<{ url: string }, null>;
}

/** 화면 코드가 쓰는 유일한 호출 함수. invoke를 직접 부르지 않는다. */
export type Call = <Name extends keyof Commands>(
  name: Name,
  args: Commands[Name]["args"],
) => Promise<Commands[Name]["result"]>;

/** Rust가 화면으로 보내는 이벤트. 작고 드문 것만 */
export interface AppEvents {
  /** 알림이나 stackmooa:// 링크로 열었을 때 */
  "open-finding": FindingRef;
  /** 업데이트를 받아 두었을 때 */
  "update-ready": UpdateInfo;
  /** 받아 둔 업데이트를 버렸을 때 */
  "update-withdrawn": UpdateWithdrawn;
  /** 창을 처음 닫았을 때(D-1) */
  "still-open": StillOpen;
  "connection-changed": ConnectionChanged;
  "demo-state": DemoState;
}

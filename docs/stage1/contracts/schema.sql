-- StackMooa 로컬 저장소 v1 (SQLite 3.37 이상)
-- Postgres로 옮길 때: STRICT와 WITHOUT ROWID를 지우고, INTEGER 시각은 BIGINT, *_json TEXT는 JSONB, REAL은 DOUBLE PRECISION으로 바꾼다.
-- 규칙: 시각은 UTC 밀리초 정수(*_ms), 참·거짓은 0/1, 이름은 소문자와 밑줄. 토큰과 웹훅 주소는 이 파일에 저장하지 않는다.

PRAGMA foreign_keys = ON;

-- ── 연결과 대상 ────────────────────────────────────────

CREATE TABLE service (                      -- 화면 하나가 보여 주는 서비스
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  settings_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(settings_json)),  -- ipc.ts의 ServiceSettings(키워드, 헬스 경로, 운영 도메인)
  created_ms    INTEGER NOT NULL
) STRICT;

CREATE TABLE connection (                   -- 공급자 토큰 하나. 값은 보안 저장소에 있고 여기에는 이름만 둔다
  id            TEXT PRIMARY KEY,
  provider      TEXT NOT NULL CHECK (provider IN ('supabase', 'vercel')),
  auth_kind     TEXT NOT NULL CHECK (auth_kind IN ('token', 'oauth')),
  secret_ref    TEXT NOT NULL,              -- 보안 저장소의 항목 이름
  status        TEXT NOT NULL CHECK (status IN ('ok', 'expired', 'invalid')),
  expires_ms    INTEGER,                    -- 토큰 만료 시각. 모르면 비운다(2-2)
  expiry_source TEXT NOT NULL DEFAULT 'unknown' CHECK (expiry_source IN ('provider', 'user', 'unknown')),
  created_ms    INTEGER NOT NULL,
  checked_ms    INTEGER
) STRICT;

CREATE TABLE resource (                     -- 공급자의 프로젝트. alias(r1, r2)만 화면과 알림에 나간다
  id            TEXT PRIMARY KEY,
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  connection_id TEXT REFERENCES connection (id) ON DELETE SET NULL,  -- 연결을 지우면 비운다. 다시 연결하면 같은 별명으로 이어진다
  provider      TEXT NOT NULL CHECK (provider IN ('supabase', 'vercel')),
  alias         TEXT NOT NULL,
  provider_id   TEXT NOT NULL,
  name          TEXT NOT NULL,
  region        TEXT,
  organization  TEXT,                       -- Supabase 조직의 slug. 플랜을 물을 때 쓴다. Vercel은 비운다
  UNIQUE (service_id, alias)
) STRICT;

CREATE TABLE node (                         -- 사용자가 끌어 옮긴 위치(H-2a). 줄이 없으면 자동 배치
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 예: data_api@r2
  moved_x       REAL NOT NULL,
  moved_y       REAL NOT NULL,
  PRIMARY KEY (service_id, id)
) STRICT;

CREATE TABLE edge (                         -- 사용자가 숨긴 길
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 예: client>data_api@r2
  hidden        INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
  PRIMARY KEY (service_id, id)
) STRICT;

CREATE TABLE topology_group (               -- 프로젝트의 이름과 지역. 가장 늦게 읽은 것 하나
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  group_id      TEXT NOT NULL,              -- 예: supabase@r2
  named_ms      INTEGER NOT NULL,           -- 이름을 읽은 때
  label_json    TEXT NOT NULL CHECK (json_valid(label_json)),
  region        TEXT,
  PRIMARY KEY (service_id, group_id)
) STRICT;

CREATE TABLE topology_seen (                -- 한 번이라도 본 곳과 부른 쪽. 지우지 않는다. 사라졌다 다시 생겨도 처음 본 때를 안다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  group_id      TEXT NOT NULL,
  kind          TEXT NOT NULL,              -- 곳의 종류(NodeKind)
  caller        TEXT NOT NULL DEFAULT '',   -- 비어 있으면 곳 자체, 아니면 그곳을 부른 쪽(Caller)
  first_seen_ms INTEGER NOT NULL,
  last_seen_ms  INTEGER NOT NULL,
  PRIMARY KEY (service_id, group_id, kind, caller)
) STRICT;

CREATE TABLE topology_read (                -- 수집마다 온전히 읽은 때 둘. 이어서 두 번 없어야 사라진 것으로 본다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  group_id      TEXT NOT NULL,
  collector_id  TEXT NOT NULL,
  newest_ms     INTEGER NOT NULL,
  before_ms     INTEGER,                    -- 그 앞에 온전히 읽은 때. 한 번뿐이면 비운다
  PRIMARY KEY (service_id, group_id, collector_id)
) STRICT;

-- ── 수집한 값 ─────────────────────────────────────────

CREATE TABLE metric_series (
  id            INTEGER PRIMARY KEY,
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  metric        TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  dims_json     TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(dims_json)),  -- 키를 가나다순으로 정렬해 저장. route는 대상마다 50개까지고 넘으면 '(other)'다
  quality       TEXT NOT NULL CHECK (quality IN ('measured', 'estimated')),
  UNIQUE (service_id, metric, target_id, dims_json)
) STRICT;

CREATE TABLE metric_point (                 -- 1분, 5분, 30분, 1시간 해상도를 한 표에 둔다. 30분은 평소값의 재료다. 하루 단위로만 오는 값은 86400이다
  series_id     INTEGER NOT NULL REFERENCES metric_series (id) ON DELETE CASCADE,
  step_sec      INTEGER NOT NULL CHECK (step_sec IN (60, 300, 1800, 3600, 86400)),
  at_ms         INTEGER NOT NULL,           -- count는 칸의 시작, gauge는 잰 시각(칸의 끝)이다
  value         REAL NOT NULL,              -- count는 합, gauge는 평균. 모르는 칸은 행을 만들지 않는다
  peak          REAL,                       -- gauge의 최댓값. 1분 칸에서는 비운다
  known_sec     INTEGER NOT NULL CHECK (known_sec > 0 AND known_sec <= step_sec),  -- 칸 가운데 정말 읽은 시간. 1분만 읽은 5분 칸을 다 읽은 것으로 세지 않는다
  PRIMARY KEY (series_id, step_sec, at_ms)
) STRICT, WITHOUT ROWID;

CREATE TABLE usual (                        -- "평소"(A-10). 하루 한 번 다시 계산한다
  series_id     INTEGER NOT NULL REFERENCES metric_series (id) ON DELETE CASCADE,
  slot          INTEGER NOT NULL,           -- UTC 기준 요일(0~6) × 48 + 30분 칸(0~47). 요일을 가리지 않는 동안은 -1 - 칸
  median        REAL NOT NULL,
  days          INTEGER NOT NULL,           -- 계산에 쓴 날 수. 7보다 작으면 "배우는 중"
  computed_ms   INTEGER NOT NULL,
  PRIMARY KEY (series_id, slot)
) STRICT, WITHOUT ROWID;

CREATE TABLE fact (                         -- 가장 최근 값만 둔다. 바뀐 기록은 event에 남는다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  fact          TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  domain        TEXT NOT NULL DEFAULT '',   -- 운영 도메인이 아닌 도메인의 값이면 그 이름. 규칙은 빈 것만 읽는다
  value_json    TEXT NOT NULL CHECK (json_valid(value_json)),
  changed_ms    INTEGER NOT NULL,
  seen_ms       INTEGER NOT NULL,
  PRIMARY KEY (service_id, fact, target_id, domain)
) STRICT;

CREATE TABLE event (                        -- 배포, 상태 변화, 공백. 타임라인(H-5)이 읽는다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 종류:출처 ID의 해시(배포는 연결된 시각도). 같은 이벤트를 두 번 넣지 않는다
  kind          TEXT NOT NULL,
  source_id     TEXT NOT NULL,              -- 출처의 ID(배포 ID 등)를 해시한 값. id에서 되짚어 읽지 않는다
  target_id     TEXT NOT NULL,
  item_id       TEXT,
  severity      TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
  confidence    TEXT NOT NULL CHECK (confidence IN ('confirmed', 'suspected')),
  message_json  TEXT NOT NULL CHECK (json_valid(message_json)),
  at_ms         INTEGER NOT NULL,
  end_ms        INTEGER,                    -- 진행 중이면 비운다
  PRIMARY KEY (service_id, id)
) STRICT;
CREATE INDEX event_by_time ON event (service_id, at_ms);

CREATE TABLE object_set (                   -- 목록을 언제 읽었는가. 줄이 없으면 읽은 적이 없고, 줄이 있는데 inventory_object가 비었으면 읽고 찾지 못한 것이다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  set_name      TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  read_ms       INTEGER NOT NULL,           -- 마지막으로 읽은 때. 일부만 읽은 것도 넣는다
  complete_ms   INTEGER,                    -- 마지막으로 끝까지 읽은 때. 없으면 비운다
  PRIMARY KEY (service_id, set_name, target_id)
) STRICT;

CREATE TABLE inventory_object (             -- Advisors 경고, 노출 파일
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  set_name      TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  object_key    TEXT NOT NULL,              -- 앱이 만든 대상 키
  provider_key  TEXT,                       -- Advisors의 cache_key. 비교용으로만 둔다
  group_key     TEXT NOT NULL,
  level         TEXT NOT NULL CHECK (level IN ('ERROR', 'WARN', 'INFO')),
  label         TEXT NOT NULL,
  attrs_json    TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(attrs_json)),
  first_seen_ms INTEGER NOT NULL,
  last_seen_ms  INTEGER NOT NULL,
  gone_ms       INTEGER,                    -- 목록에서 사라진 시각. 지우지 않고 남겨 다시 나타났는지 안다
  PRIMARY KEY (service_id, set_name, target_id, object_key)
) STRICT;

CREATE TABLE intent_answer (                -- "의도한 건가요?"의 답(A-14). 이 컴퓨터에만 둔다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  set_name      TEXT NOT NULL,
  object_key    TEXT NOT NULL,
  answer        TEXT NOT NULL CHECK (answer IN ('intended', 'not_intended', 'unsure')),
  level_then    TEXT NOT NULL CHECK (level_then IN ('ERROR', 'WARN', 'INFO')),  -- 등급이 오르면 "의도했어요"를 푼다
  answered_ms   INTEGER NOT NULL,
  PRIMARY KEY (service_id, set_name, object_key)
) STRICT;

-- ── 판단한 결과 ────────────────────────────────────────

CREATE TABLE finding (
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 규칙|대상|묶음
  opened_ms     INTEGER NOT NULL,           -- 같은 문제가 1시간 넘게 지나 다시 생기면 새 행이 된다. 1시간 안이면 이 행을 다시 연다(9-2)
  rule_id       TEXT NOT NULL,
  source_id     TEXT NOT NULL,              -- 감시 항목이나 점검의 ID
  nature        TEXT NOT NULL CHECK (nature IN ('incident', 'preventive')),
  severity      TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
  confidence    TEXT NOT NULL CHECK (confidence IN ('confirmed', 'suspected')),
  status        TEXT NOT NULL CHECK (status IN ('open', 'resolved', 'accepted')),
  body_json     TEXT NOT NULL CHECK (json_valid(body_json)),  -- 문장, 끝났다는 문장, 가장 높았던 등급, 근거, 강조할 대상, 문서 링크, 의도를 묻는 물음과 대상, 함께 볼 배포
  updated_ms    INTEGER NOT NULL,
  resolved_ms   INTEGER,
  reopened      INTEGER NOT NULL DEFAULT 0, -- 닫힌 지 1시간 안에 다시 열린 횟수
  unconfirmed_ms INTEGER,                   -- 이때부터 아직 있는지 확인하지 못함(8-3)
  folded_ms     INTEGER,                    -- 사용자가 "접어 두기"를 누른 시각(A-15). 등급이 오르면 NULL로 되돌린다
  steps_json    TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(steps_json)),  -- 열릴 때와 심해질 때마다의 시각, 등급, 제목, 가장 심했던 순간의 제목과 근거
  was_shown     INTEGER NOT NULL DEFAULT 0 CHECK (was_shown IN (0, 1)),  -- 마지막으로 판단했을 때 화면에 있었는가(다른 문제 뒤에 숨지 않았는가). 다시 생긴 문제의 지난번을 타임라인에 남길 때 본다
  PRIMARY KEY (service_id, id, opened_ms)
) STRICT;
CREATE INDEX finding_open ON finding (service_id, status, severity);

CREATE TABLE unread_time (                  -- 읽지 못했던 곳과 시간. 나중에 채워도 자국이 남게 하루 동안 둔다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  target_id     TEXT NOT NULL,
  from_ms       INTEGER NOT NULL,
  to_ms         INTEGER,                    -- 아직 읽지 못하면 NULL
  PRIMARY KEY (service_id, target_id, from_ms)
) STRICT;

CREATE TABLE finding_ack (                  -- "확인했어요"(A-17). 닫혔다 다시 열려도 남고, 더 나빠지면 지운다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  finding_id    TEXT NOT NULL,
  severity_then TEXT NOT NULL CHECK (severity_then IN ('info', 'warning', 'critical')),
  measure_then  REAL,                       -- 답할 때의 worseBy 값(실패율)
  answered_ms   INTEGER NOT NULL,
  PRIMARY KEY (service_id, finding_id)
) STRICT;

CREATE TABLE rule_off (                     -- 사용자가 끈 규칙(A-17)
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  rule_id       TEXT NOT NULL,
  off_ms        INTEGER NOT NULL,
  PRIMARY KEY (service_id, rule_id)
) STRICT;

CREATE TABLE rule_state (                   -- 앱을 껐다 켜도 지속 시간(A-3)을 이어서 센다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  rule_id       TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  group_key     TEXT NOT NULL DEFAULT '',  -- 묶음마다 보는 규칙만 '|이름'을 적는다. 이름이 빈 묶음도 있어서 앞의 |로 구별한다
  verdict       TEXT NOT NULL CHECK (verdict IN ('clear', 'firing', 'insufficient', 'learning', 'unavailable', 'not_applicable')),
  reason        TEXT,
  judged_ms     INTEGER NOT NULL,           -- 마지막으로 돌린 때. 3분 넘게 비면 이어진 시간을 처음부터 다시 센다
  measure       REAL,                       -- worseBy 값
  pending_json  TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(pending_json)),  -- 심각도마다 조건이 참이 된 시각
  clear_ms      INTEGER,                    -- 조건이 풀린 시각. 지속 시간이 지나면 정상화로 본다
  led_over_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(led_over_json)),  -- 더 심해서 앞에 선 적이 있는, 이 문제를 덮던 문제의 id들. 닫힐 때까지 남는다
  opened_ms     INTEGER,                    -- 이 상태가 가리키는 finding의 opened_ms. NULL이면 문제가 없다
  about_json    TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(about_json)),  -- 못 읽게 된 것을 말하는 열린 문제가 다루는 항목들과, 저마다 마지막으로 실패한 때. 그 뒤에 읽었다는 증거가 있어야 "다시 읽는다"고 한다
  PRIMARY KEY (service_id, rule_id, target_id, group_key)
) STRICT;

CREATE TABLE coverage (                     -- 권한 점검(C-7)과 "확인 불가"
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  item_id       TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  capability    TEXT NOT NULL CHECK (capability IN ('on', 'needs_setup', 'unsupported', 'not_applicable')),
  reading       TEXT CHECK (reading IN ('ok', 'unavailable')),
  reason        TEXT,
  missing_json  TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(missing_json)),
  since_ms      INTEGER,                    -- 지금 상태가 시작된 때. 한 번도 읽어 보지 않았으면 비운다
  success_ms    INTEGER,
  attempt_ms    INTEGER,
  stale_ms      INTEGER,                    -- 이때까지 새로 읽지 못하면 "확인 불가"다(1-4)
  PRIMARY KEY (service_id, item_id, target_id)
) STRICT;

-- ── 감시와 알림의 기록 ────────────────────────────────────

CREATE TABLE monitor_run (                  -- 앱이 켜져 있던 구간. 사이가 비면 꺼져 있던 시간이다(D-4)
  id            INTEGER PRIMARY KEY,
  started_ms    INTEGER NOT NULL,
  alive_ms      INTEGER NOT NULL            -- 1분마다 고친다
) STRICT;

CREATE TABLE collector_state (
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  collector_id  TEXT NOT NULL,
  target_id     TEXT NOT NULL,
  next_ms       INTEGER NOT NULL,
  cursor_json   TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(cursor_json)),  -- 마지막으로 읽은 시각, 이전 카운터 값
  failures      INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (service_id, collector_id, target_id)
) STRICT;

CREATE TABLE ai_setup (                     -- 고른 AI(L-1). 키는 보안 저장소에 있고 여기에는 이름만 둔다. 이름이 없는 키는 주인이 없는 것이라 지울 수 있다
  id            INTEGER PRIMARY KEY CHECK (id = 1),  -- 하나만 고른다
  provider      TEXT NOT NULL CHECK (provider IN ('openai', 'anthropic', 'gemini', 'openai_compatible')),
  model         TEXT NOT NULL,
  base_url      TEXT,                       -- openai_compatible일 때만 쓴다
  secret_ref    TEXT,                       -- 보안 저장소의 항목 이름. 키가 없으면 비운다
  updated_ms    INTEGER NOT NULL
) STRICT;

CREATE TABLE channel (                      -- 알림 채널. 웹훅 주소는 보안 저장소에 있다
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('discord', 'slack', 'os')),
  secret_ref    TEXT,
  enabled       INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  problem       TEXT                        -- 401, 403, 404, 410처럼 더 보낼 수 없는 이유. 홈의 brokenChannels가 읽는다
) STRICT;

CREATE TABLE notice_state (                 -- 문제마다 마지막으로 무엇을 알렸는지. 다시 켜도 두 번 알리거나 빠뜨리지 않는다(9-1). 판단과 같은 트랜잭션에서 쓴다. 채널이 없어도 적는다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  finding_id    TEXT NOT NULL,
  opened_ms     INTEGER NOT NULL,           -- 몇 번째 문제인지
  told_ms       INTEGER NOT NULL,
  kind          TEXT NOT NULL CHECK (kind IN ('opened', 'worse', 'new_subjects', 'reminder', 'recovered')),
  severity      TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
  subjects_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(subjects_json)),  -- 그때 걸려 있던 대상(A-13)
  acknowledged  INTEGER NOT NULL DEFAULT 0 CHECK (acknowledged IN (0, 1)),
  PRIMARY KEY (service_id, finding_id)
) STRICT;

CREATE TABLE notification (                 -- 보낼 알림과 보낸 알림. 판단과 같은 트랜잭션에서 줄을 세운다. 본문은 두지 않는다
  id            INTEGER PRIMARY KEY,
  public_id     TEXT NOT NULL,              -- 링크에 넣는 무작위 값. finding_id에는 테이블 이름이 들어갈 수 있어 밖으로 보내지 않는다. 한 메시지로 묶인 행은 같은 값을 쓴다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  finding_id    TEXT NOT NULL,
  opened_ms     INTEGER NOT NULL,           -- 몇 번째 문제인지. finding의 opened_ms와 같다(9-5)
  channel_id    TEXT NOT NULL REFERENCES channel (id) ON DELETE CASCADE,
  kind          TEXT NOT NULL CHECK (kind IN ('opened', 'worse', 'new_subjects', 'reminder', 'recovered')),  -- new_subjects: 이미 알린 점검에 새 대상이 걸림(A-13)
  dedupe_key    TEXT NOT NULL,              -- 문제, 열린 시각, 종류, 판단한 시각. 같은 알림이 두 번 줄 서지 않는다
  created_ms    INTEGER NOT NULL,
  attempts      INTEGER NOT NULL DEFAULT 0, -- 보내기 직전에 올린다. 0이 아닌데 queued면 보내다가 꺼진 것이다
  next_ms       INTEGER,                    -- 다음에 보낼 때. 끝났으면 비운다
  sent_ms       INTEGER,
  result        TEXT NOT NULL CHECK (result IN ('queued', 'sent', 'failed', 'dropped')),
  UNIQUE (channel_id, dedupe_key)
) STRICT;
CREATE INDEX notification_waiting ON notification (next_ms) WHERE result = 'queued';
CREATE INDEX notification_by_link ON notification (public_id);

CREATE TABLE log_sample (                   -- 문제가 생겼을 때만 몇 줄 남긴다. 가린 뒤에 저장하고 7일 뒤 지운다
  id            INTEGER PRIMARY KEY,
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  finding_id    TEXT NOT NULL,
  opened_ms     INTEGER NOT NULL,           -- 몇 번째 문제의 로그인지(9-5)
  target_id     TEXT NOT NULL,
  at_ms         INTEGER NOT NULL,
  line          TEXT NOT NULL CHECK (length(line) <= 2000)  -- store는 redact()가 만든 Redacted 타입만 받는다
) STRICT;

CREATE TABLE setting (
  name          TEXT PRIMARY KEY,
  value_json    TEXT NOT NULL CHECK (json_valid(value_json))
) STRICT;

PRAGMA user_version = 5;

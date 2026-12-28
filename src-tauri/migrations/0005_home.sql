-- 첫 화면이 지난 일을 그때 맞던 말로 적으려면 두 가지를 기억해야 한다. 문제가 열리고 심해질 때 한 말, 그리고 읽지 못했던 시간이다.

ALTER TABLE finding RENAME TO finding_before;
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
INSERT INTO finding (service_id, id, opened_ms, rule_id, source_id, nature, severity, confidence, status, body_json, updated_ms, resolved_ms, reopened, unconfirmed_ms, folded_ms)
SELECT service_id, id, opened_ms, rule_id, source_id, nature, severity, confidence, status, body_json, updated_ms, resolved_ms, reopened, unconfirmed_ms, folded_ms FROM finding_before;
DROP TABLE finding_before;
CREATE INDEX finding_open ON finding (service_id, status, severity);

CREATE TABLE unread_time (                  -- 읽지 못했던 곳과 시간. 나중에 채워도 자국이 남게 하루 동안 둔다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  target_id     TEXT NOT NULL,
  from_ms       INTEGER NOT NULL,
  to_ms         INTEGER,                    -- 아직 읽지 못하면 NULL
  PRIMARY KEY (service_id, target_id, from_ms)
) STRICT;

ALTER TABLE rule_state RENAME TO rule_state_before;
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
INSERT INTO rule_state (service_id, rule_id, target_id, group_key, verdict, reason, judged_ms, measure, pending_json, clear_ms, led_over_json, opened_ms)
SELECT service_id, rule_id, target_id, group_key, verdict, reason, judged_ms, measure, pending_json, clear_ms, led_over_json, opened_ms FROM rule_state_before;
DROP TABLE rule_state_before;

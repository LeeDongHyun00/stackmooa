-- 규칙마다의 상태가 어느 문제를 가리키는지 적는다. 같은 id의 문제가 여러 번 있었을 수 있어서, 가장 늦은 것이라고 짐작하지 않는다.
-- 지금까지 이 표에 적은 판은 없다.

DROP TABLE rule_state;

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
  PRIMARY KEY (service_id, rule_id, target_id, group_key)
) STRICT;

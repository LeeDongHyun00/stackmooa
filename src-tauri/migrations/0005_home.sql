-- 첫 화면이 지난 일을 그때 맞던 말로 적으려면 두 가지를 기억해야 한다. 문제가 열리고 심해질 때 한 말, 그리고 읽지 못했던 시간이다.

ALTER TABLE finding ADD COLUMN steps_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(steps_json));  -- 열릴 때와 심해질 때마다의 시각, 등급, 제목, 가장 심했던 순간의 제목과 근거

CREATE TABLE unread_time (                  -- 읽지 못했던 곳과 시간. 나중에 채워도 자국이 남게 하루 동안 둔다
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  target_id     TEXT NOT NULL,
  from_ms       INTEGER NOT NULL,
  to_ms         INTEGER,                    -- 아직 읽지 못하면 NULL
  PRIMARY KEY (service_id, target_id, from_ms)
) STRICT;

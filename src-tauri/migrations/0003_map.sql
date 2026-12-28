-- 3판. 지도는 본 것(topology_seen)과 읽은 때(topology_read)에서 읽을 때마다 만든다. 만든 지도를 따로 적어 두면 둘이 어긋날 수 있다.
-- 그래서 node와 edge에는 사용자가 정한 것만 남긴다. 지금까지 이 두 표에 적은 판은 없지만, 있다면 정한 것은 옮긴다.

CREATE TABLE topology_group (               -- 프로젝트의 이름과 지역. 가장 늦게 읽은 것 하나
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  group_id      TEXT NOT NULL,              -- 예: supabase@r2
  named_ms      INTEGER NOT NULL,           -- 이름을 읽은 때
  label_json    TEXT NOT NULL CHECK (json_valid(label_json)),
  region        TEXT,
  PRIMARY KEY (service_id, group_id)
) STRICT;

ALTER TABLE node RENAME TO node_before;
CREATE TABLE node (                         -- 사용자가 끌어 옮긴 위치(H-2a). 줄이 없으면 자동 배치
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 예: data_api@r2
  moved_x       REAL NOT NULL,
  moved_y       REAL NOT NULL,
  PRIMARY KEY (service_id, id)
) STRICT;
INSERT INTO node SELECT service_id, id, moved_x, moved_y FROM node_before WHERE moved_x IS NOT NULL AND moved_y IS NOT NULL;
DROP TABLE node_before;

ALTER TABLE edge RENAME TO edge_before;
CREATE TABLE edge (                         -- 사용자가 숨긴 길
  service_id    TEXT NOT NULL REFERENCES service (id) ON DELETE CASCADE,
  id            TEXT NOT NULL,              -- 예: client>data_api@r2
  hidden        INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
  PRIMARY KEY (service_id, id)
) STRICT;
INSERT INTO edge SELECT service_id, id, hidden FROM edge_before WHERE hidden = 1;
DROP TABLE edge_before;

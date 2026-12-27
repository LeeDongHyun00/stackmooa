-- 2판. 연결을 지워도 그 연결로 보던 프로젝트는 남는다. 다시 연결하면 같은 별명(r1, r2)으로 이어진다.
-- 이 표를 가리키는 표는 없다. 정의의 글자가 설계(schema.sql)와 같도록 이름을 바꾸지 않고 새로 만든다.

CREATE TEMP TABLE resource_before AS SELECT r.*, c.provider FROM resource r JOIN connection c ON c.id = r.connection_id;
DROP TABLE resource;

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
INSERT INTO resource (id, service_id, connection_id, provider, alias, provider_id, name, region)
SELECT id, service_id, connection_id, provider, alias, provider_id, name, region FROM temp.resource_before;
DROP TABLE temp.resource_before;

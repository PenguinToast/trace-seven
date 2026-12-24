CREATE TABLE IF NOT EXISTS native_archives (
  kind text NOT NULL CHECK (kind IN ('match', 'room')),
  id text NOT NULL,
  metadata jsonb NOT NULL,
  payload bytea NOT NULL,
  PRIMARY KEY (kind, id)
);

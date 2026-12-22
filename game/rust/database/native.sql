-- Keep native games separate until the engine can restore every historical game.
CREATE TABLE IF NOT EXISTS native_matches (
  id text PRIMARY KEY,
  data jsonb NOT NULL,
  owners text[] NOT NULL,
  updated bigint NOT NULL
);
CREATE INDEX IF NOT EXISTS native_matches_owners ON native_matches USING gin (owners);
CREATE INDEX IF NOT EXISTS native_matches_updated ON native_matches (updated DESC, id);

CREATE TABLE IF NOT EXISTS native_steps (
  id text NOT NULL REFERENCES native_matches (id) ON DELETE CASCADE,
  rev integer NOT NULL,
  parent integer NOT NULL,
  frame bytea NOT NULL,
  PRIMARY KEY (id, rev)
);

CREATE TABLE IF NOT EXISTS native_rooms (
  id text PRIMARY KEY,
  data jsonb NOT NULL
);

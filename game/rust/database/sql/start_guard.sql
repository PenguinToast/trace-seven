
  CREATE TABLE IF NOT EXISTS game_start_guards (
    request text PRIMARY KEY,
    expires timestamptz NOT NULL DEFAULT (clock_timestamp() + interval '24 hours')
  );
  CREATE INDEX IF NOT EXISTS game_start_guards_expiry ON game_start_guards(expires);

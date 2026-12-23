
CREATE TABLE game_releases (
  number bigint PRIMARY KEY CHECK (number > 0),
  commit_sha text NOT NULL,
  notes jsonb NOT NULL,
  first_live timestamptz NOT NULL DEFAULT now()
)
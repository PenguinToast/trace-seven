
  ALTER TABLE matches ADD COLUMN IF NOT EXISTS puzzle_id text GENERATED ALWAYS AS (data::json->>'puzzle') STORED;
  CREATE INDEX IF NOT EXISTS matches_puzzle ON matches (puzzle_id) WHERE puzzle_id IS NOT NULL;
  CREATE TABLE IF NOT EXISTS puzzle_comments (
    n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    puzzle text NOT NULL,
    owner text NOT NULL REFERENCES accounts(owner) ON DELETE CASCADE,
    text text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
  );
  CREATE INDEX IF NOT EXISTS puzzle_comments_page ON puzzle_comments (puzzle, n DESC);
  CREATE INDEX IF NOT EXISTS puzzle_comments_owner ON puzzle_comments (owner, created_at);


  CREATE TABLE IF NOT EXISTS puzzle_drafts (
    id text PRIMARY KEY,
    owner text NOT NULL REFERENCES accounts(owner) ON DELETE CASCADE,
    revision integer NOT NULL DEFAULT 1,
    updated timestamptz NOT NULL DEFAULT now(),
    definition jsonb NOT NULL,
    edition text UNIQUE,
    published jsonb,
    published_at timestamptz,
    link_key text,
    CHECK ((edition IS NULL) = (published IS NULL)),
    CHECK ((edition IS NULL) = (published_at IS NULL)),
    CHECK (link_key IS NULL OR edition IS NOT NULL)
  );
  CREATE INDEX IF NOT EXISTS puzzle_drafts_owner ON puzzle_drafts(owner);
  CREATE INDEX IF NOT EXISTS puzzle_drafts_public ON puzzle_drafts(published_at, edition)
    WHERE edition IS NOT NULL AND link_key IS NULL;
  CREATE TABLE IF NOT EXISTS puzzle_snapshots (
    match_id text PRIMARY KEY REFERENCES matches(id) ON DELETE CASCADE,
    definition jsonb NOT NULL,
    author text NOT NULL
  );

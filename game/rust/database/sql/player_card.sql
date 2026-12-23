
  CREATE TABLE IF NOT EXISTS player_cards (
    owner text PRIMARY KEY REFERENCES accounts(owner) ON DELETE CASCADE,
    privacy jsonb NOT NULL,
    revision integer NOT NULL CHECK (revision > 0),
    link_key text UNIQUE,
    CHECK (privacy->>'audience' IS NOT NULL AND (
      (privacy->>'audience' = 'private' AND link_key IS NULL)
      OR (privacy->>'audience' IN ('link','public') AND link_key IS NOT NULL)
    ))
  );

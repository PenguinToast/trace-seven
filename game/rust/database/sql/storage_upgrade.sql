
  ALTER TABLE decisions ADD COLUMN IF NOT EXISTS memory_rev integer;
  ALTER TABLE receipts ADD COLUMN IF NOT EXISTS created_at timestamptz NOT NULL DEFAULT now();
  CREATE INDEX IF NOT EXISTS receipts_expiry ON receipts(created_at);
  CREATE INDEX IF NOT EXISTS receipts_recent ON receipts(owner,created_at DESC);


  ALTER TABLE sessions ADD COLUMN IF NOT EXISTS signed_in_at timestamptz;

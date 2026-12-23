
  ALTER TABLE account_attempts ADD COLUMN IF NOT EXISTS pool text NOT NULL DEFAULT 'account';

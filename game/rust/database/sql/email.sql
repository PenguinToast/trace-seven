
  ALTER TABLE accounts ADD COLUMN IF NOT EXISTS google_subject text UNIQUE;
  DO $migration$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_attribute WHERE attrelid='accounts'::regclass
                   AND attname='legacy_storage_name' AND NOT attisdropped) THEN
      ALTER TABLE accounts ADD COLUMN legacy_storage_name text;
      UPDATE accounts SET legacy_storage_name=username;
    END IF;
  END $migration$;
  CREATE UNIQUE INDEX IF NOT EXISTS accounts_display_name ON accounts(lower(username));
  CREATE TABLE IF NOT EXISTS email_verifications (
    token text PRIMARY KEY, email text NOT NULL, purpose text NOT NULL,
    owner text REFERENCES accounts(owner) ON DELETE CASCADE, google_subject text,
    expires timestamptz NOT NULL,
    CHECK ((purpose='verify' AND owner IS NULL AND google_subject IS NULL)
        OR (purpose='link-email' AND owner IS NOT NULL AND google_subject IS NULL)
        OR (purpose='google-email' AND owner IS NULL AND google_subject IS NOT NULL))
  );
  CREATE INDEX IF NOT EXISTS email_verifications_expiry ON email_verifications(expires);
  CREATE INDEX IF NOT EXISTS email_verifications_email ON email_verifications(email);

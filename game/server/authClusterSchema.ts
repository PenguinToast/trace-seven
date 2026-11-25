export const authClusterSchema = `
  CREATE TABLE IF NOT EXISTS account_attempts(
    bucket text PRIMARY KEY, expires timestamptz NOT NULL, attempts integer NOT NULL
  );
  CREATE INDEX IF NOT EXISTS account_attempts_expiry ON account_attempts(expires);
`

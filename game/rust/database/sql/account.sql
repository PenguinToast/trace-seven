
  CREATE TABLE IF NOT EXISTS accounts (
    owner text PRIMARY KEY, username text UNIQUE NOT NULL, password text,
    recovery text NOT NULL, profile text NOT NULL, version integer NOT NULL DEFAULT 1,
    created timestamptz NOT NULL DEFAULT now()
  );
  ALTER TABLE accounts ADD COLUMN IF NOT EXISTS email text CHECK (email = lower(email));
  ALTER TABLE accounts ALTER COLUMN password DROP NOT NULL;
  CREATE UNIQUE INDEX IF NOT EXISTS accounts_verified_email ON accounts(email) WHERE email IS NOT NULL;
  CREATE TABLE IF NOT EXISTS sessions (
    token text PRIMARY KEY, owner text NOT NULL REFERENCES accounts(owner) ON DELETE CASCADE,
    expires timestamptz NOT NULL
  );
  CREATE INDEX IF NOT EXISTS sessions_owner ON sessions(owner);
  CREATE INDEX IF NOT EXISTS sessions_expiry ON sessions(expires);


  CREATE TABLE IF NOT EXISTS join_push_keys (
    id boolean PRIMARY KEY CHECK (id), private_key text NOT NULL
  );
  CREATE TABLE IF NOT EXISTS join_push_devices (
    fingerprint text PRIMARY KEY,
    session text NOT NULL UNIQUE REFERENCES sessions(token) ON DELETE CASCADE,
    subscription jsonb NOT NULL, locale text NOT NULL,
    expires timestamptz NOT NULL DEFAULT 'infinity'
  );
  CREATE TABLE IF NOT EXISTS join_push_deliveries (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    device text NOT NULL REFERENCES join_push_devices(fingerprint) ON DELETE CASCADE,
    room text NOT NULL, sender text NOT NULL,
    due timestamptz DEFAULT now(), attempts integer NOT NULL DEFAULT 0,
    expires timestamptz NOT NULL DEFAULT now() + interval '5 minutes',
    UNIQUE (device, room, sender)
  );
  CREATE INDEX IF NOT EXISTS join_push_due ON join_push_deliveries(due) WHERE due IS NOT NULL;
  CREATE INDEX IF NOT EXISTS join_push_expiry ON join_push_deliveries(expires);

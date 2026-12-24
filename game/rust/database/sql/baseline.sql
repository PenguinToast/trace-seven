-- Fresh schema 29. The initializer selects one empty schema and holds the
-- writer lease. It seeds the puzzle catalog and signing key in the same
-- transaction. Managed installations also get a ledger and runtime grants.

-- Accounts and sessions
CREATE TABLE accounts (
  owner text PRIMARY KEY,
  username text UNIQUE NOT NULL,
  password text,
  recovery text NOT NULL,
  profile text NOT NULL,
  version integer NOT NULL DEFAULT 1,
  created timestamptz NOT NULL DEFAULT now(),
  email text CHECK (email = lower(email)),
  google_subject text UNIQUE,
  legacy_storage_name text,
  auto_share_replay boolean,
  timing_defaults jsonb,
  room_defaults jsonb
);
CREATE UNIQUE INDEX accounts_verified_email ON accounts (email) WHERE email IS NOT NULL;
CREATE UNIQUE INDEX accounts_display_name ON accounts (lower(username));

CREATE TABLE sessions (
  token text PRIMARY KEY,
  owner text NOT NULL REFERENCES accounts (owner) ON DELETE CASCADE,
  expires timestamptz NOT NULL,
  signed_in_at timestamptz
);
CREATE INDEX sessions_owner ON sessions (owner);
CREATE INDEX sessions_expiry ON sessions (expires);

CREATE TABLE account_attempts (
  bucket text PRIMARY KEY,
  expires timestamptz NOT NULL,
  attempts integer NOT NULL,
  pool text NOT NULL DEFAULT 'account'
);
CREATE INDEX account_attempts_expiry ON account_attempts (expires);

CREATE TABLE email_verifications (
  token text PRIMARY KEY,
  email text NOT NULL,
  purpose text NOT NULL,
  owner text REFERENCES accounts (owner) ON DELETE CASCADE,
  google_subject text,
  expires timestamptz NOT NULL,
  CHECK ((purpose = 'verify' AND owner IS NULL AND google_subject IS NULL)
      OR (purpose = 'link-email' AND owner IS NOT NULL AND google_subject IS NULL)
      OR (purpose = 'google-email' AND owner IS NULL AND google_subject IS NOT NULL))
);
CREATE INDEX email_verifications_expiry ON email_verifications (expires);
CREATE INDEX email_verifications_email ON email_verifications (email);

CREATE TABLE player_cards (
  owner text PRIMARY KEY REFERENCES accounts (owner) ON DELETE CASCADE,
  privacy jsonb NOT NULL,
  revision integer NOT NULL CHECK (revision > 0),
  link_key text UNIQUE,
  CHECK (privacy->>'audience' IS NOT NULL AND (
    (privacy->>'audience' = 'private' AND link_key IS NULL)
    OR (privacy->>'audience' IN ('link', 'public') AND link_key IS NOT NULL)
  ))
);

CREATE TABLE player_rewards (
  owner text NOT NULL,
  id text NOT NULL,
  PRIMARY KEY (owner, id)
);

-- Lobby and push notifications
CREATE TABLE lobby_messages (
  n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  owner text NOT NULL,
  text text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE join_push_keys (
  id boolean PRIMARY KEY CHECK (id),
  private_key text NOT NULL
);

CREATE TABLE join_push_devices (
  fingerprint text PRIMARY KEY,
  session text NOT NULL UNIQUE REFERENCES sessions (token) ON DELETE CASCADE,
  subscription jsonb NOT NULL,
  locale text NOT NULL,
  expires timestamptz NOT NULL DEFAULT 'infinity'
);

CREATE TABLE join_push_deliveries (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  device text NOT NULL REFERENCES join_push_devices (fingerprint) ON DELETE CASCADE,
  room text NOT NULL,
  sender text NOT NULL,
  due timestamptz DEFAULT now(),
  attempts integer NOT NULL DEFAULT 0,
  expires timestamptz NOT NULL DEFAULT now() + interval '5 minutes',
  UNIQUE (device, room, sender)
);
CREATE INDEX join_push_due ON join_push_deliveries (due) WHERE due IS NOT NULL;
CREATE INDEX join_push_expiry ON join_push_deliveries (expires);

-- Releases and reports
CREATE TABLE game_releases (
  number bigint PRIMARY KEY CHECK (number > 0),
  commit_sha text NOT NULL,
  notes jsonb NOT NULL,
  first_live timestamptz NOT NULL DEFAULT now(),
  notes_id text UNIQUE
);

CREATE TABLE game_release_changes (
  change_id text PRIMARY KEY,
  number bigint NOT NULL REFERENCES game_releases (number)
);

CREATE TABLE bug_reports (
  id text PRIMARY KEY,
  created_at timestamptz NOT NULL DEFAULT now(),
  resolved_at timestamptz,
  reporter text NOT NULL,
  description text NOT NULL,
  context jsonb NOT NULL
);
CREATE INDEX bug_reports_quota ON bug_reports (reporter, created_at);
CREATE INDEX bug_reports_inbox ON bug_reports ((resolved_at IS NOT NULL), created_at DESC, id DESC);

CREATE TABLE bug_report_mail (
  report_id text PRIMARY KEY REFERENCES bug_reports (id) ON DELETE CASCADE,
  reply_to text,
  attempts integer NOT NULL DEFAULT 0,
  uncertain_since timestamptz,
  next_attempt timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX bug_report_mail_due ON bug_report_mail (next_attempt, report_id);

CREATE TABLE admin_accounts (
  owner text PRIMARY KEY REFERENCES accounts (owner) ON DELETE CASCADE
);

-- The runtime receives separate read and resolution privileges on this view.
CREATE VIEW admin_reports AS
  SELECT id, created_at, resolved_at, reporter, description, context FROM bug_reports;

-- Puzzles
CREATE TABLE puzzle_catalog (
  id text PRIMARY KEY,
  ordinal bigint GENERATED ALWAYS AS IDENTITY,
  definition jsonb NOT NULL CHECK ((definition->>'id' = id) IS TRUE)
);

CREATE TABLE puzzle_drafts (
  id text PRIMARY KEY,
  owner text NOT NULL REFERENCES accounts (owner) ON DELETE CASCADE,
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
CREATE INDEX puzzle_drafts_owner ON puzzle_drafts (owner);
CREATE INDEX puzzle_drafts_public ON puzzle_drafts (published_at, edition)
  WHERE edition IS NOT NULL AND link_key IS NULL;

CREATE TABLE puzzle_comments (
  n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  puzzle text NOT NULL,
  owner text NOT NULL REFERENCES accounts (owner) ON DELETE CASCADE,
  text text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX puzzle_comments_page ON puzzle_comments (puzzle, n DESC);
CREATE INDEX puzzle_comments_owner ON puzzle_comments (owner, created_at);

CREATE TABLE puzzle_stats (
  puzzle text NOT NULL,
  player bytea NOT NULL,
  solved boolean NOT NULL,
  rewinds bigint NOT NULL,
  restarts bigint NOT NULL,
  PRIMARY KEY (puzzle, player)
);

-- Live games and durable command results
CREATE TABLE choice_signing (
  id boolean PRIMARY KEY CHECK (id),
  secret bytea NOT NULL CHECK (octet_length(secret) = 32)
);

CREATE TABLE game_start_guards (
  request text PRIMARY KEY,
  expires timestamptz NOT NULL DEFAULT (clock_timestamp() + interval '24 hours')
);
CREATE INDEX game_start_guards_expiry ON game_start_guards (expires);

CREATE TABLE receipts (
  owner text NOT NULL,
  id text NOT NULL,
  hash text NOT NULL,
  result text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (owner, id)
);
CREATE INDEX receipts_expiry ON receipts (created_at);
CREATE INDEX receipts_recent ON receipts (owner, created_at DESC);

CREATE TABLE native_bootstrap (
  task text PRIMARY KEY
);

CREATE TABLE native_rooms (
  id text PRIMARY KEY,
  data jsonb NOT NULL
);

CREATE TABLE native_matches (
  id text PRIMARY KEY,
  data jsonb NOT NULL,
  owners text[] NOT NULL,
  updated bigint NOT NULL
);
CREATE INDEX native_matches_owners ON native_matches USING gin (owners);
CREATE INDEX native_matches_updated ON native_matches (updated DESC, id);

-- Keep compressed checkpoints just over 2 KiB inline with their history.
CREATE TABLE native_steps (
  id text NOT NULL REFERENCES native_matches (id) ON DELETE CASCADE,
  rev integer NOT NULL,
  parent integer NOT NULL,
  frame bytea NOT NULL,
  PRIMARY KEY (id, rev)
) WITH (toast_tuple_target = 4096);

-- Historical recordings
CREATE TYPE match_summary AS (
  at bigint, activity bigint, guest_expires bigint, open_expires bigint, replay_expires bigint,
  finished boolean, pruned boolean, missing_totals boolean, has_room boolean,
  kind text, search text
);

CREATE FUNCTION match_summary_for(id text, c text, r text, data text)
RETURNS match_summary LANGUAGE plpgsql IMMUTABLE AS $$
  DECLARE summary record;
  BEGIN
    SELECT g.at, coalesce(g."lastActiveAt", g.at), g."guestExpiresAt",
      CASE WHEN g.winner IS NULL THEN g."openExpiresAt" END,
      CASE WHEN g.winner IS NOT NULL THEN g."replayExpiresAt" END,
      g.winner IS NOT NULL, g."replayExpired" IS TRUE,
      g.winner IS NOT NULL AND g."replayExpired" IS NOT TRUE
        AND (g.scorecards IS NULL OR g.scorecards->>'branch' IS DISTINCT FROM g.branch::text),
      g.room IS NOT NULL,
      CASE WHEN g.room IS NULL AND (c='AI' OR r='AI') THEN 'solo'
           WHEN g.room IS NOT NULL AND g.listed IS NOT TRUE AND g."publicSeats" IS NOT TRUE THEN 'private'
           ELSE 'public' END,
      concat_ws(' ', id, g.title, '@' || (g.seats#>>'{corp,name}'), '@' || (g.seats#>>'{runner,name}'))
    INTO summary FROM json_to_record(data::json) AS g(
      at bigint, "lastActiveAt" bigint, title text, seats jsonb, winner text, room text, listed boolean, "publicSeats" boolean,
      "guestExpiresAt" bigint, "openExpiresAt" bigint, "replayExpiresAt" bigint, "replayExpired" boolean,
      scorecards json, branch int);
    RETURN summary;
  END
  $$;

-- Project signed facts once per write. Guest claims, link revocations and
-- heist abandonment can change independently of the original recording.
CREATE TABLE native_archives (
  kind text NOT NULL CHECK (kind IN ('match', 'room')),
  id text NOT NULL,
  metadata jsonb NOT NULL,
  payload bytea NOT NULL,
  c text GENERATED ALWAYS AS (metadata->>'c') STORED,
  r text GENERATED ALWAYS AS (metadata->>'r') STORED,
  puzzle_id text GENERATED ALWAYS AS (
    CASE WHEN kind = 'match' THEN (metadata->>'data')::json->>'puzzle' END) STORED,
  original_summary match_summary GENERATED ALWAYS AS (
    CASE WHEN kind = 'match' THEN match_summary_for(id, metadata->>'c', metadata->>'r', metadata->>'data') END) STORED,
  retained integer[] NOT NULL DEFAULT '{}',
  reported integer[] NOT NULL DEFAULT '{}',
  claimed_name text,
  -- NULL reads the signed grants. Keep the branch object after revocation
  -- of the last link so the original grant cannot reappear.
  replay_links jsonb CHECK (replay_links IS NULL OR (
    kind = 'match' AND jsonb_typeof(replay_links) = 'object'
    AND jsonb_typeof(replay_links->'branch') = 'number'
  ) IS TRUE),
  abandoned boolean NOT NULL DEFAULT false,
  PRIMARY KEY (kind, id)
);
CREATE INDEX archive_corp ON native_archives (c) WHERE kind = 'match';
CREATE INDEX archive_runner ON native_archives (r) WHERE kind = 'match';
CREATE INDEX archive_puzzle ON native_archives (puzzle_id) WHERE kind = 'match';

CREATE VIEW archived_matches AS
WITH recordings AS (
  SELECT id,c,r,puzzle_id,original_summary,metadata->>'data' AS original,
    claimed_name,abandoned,retained,reported,replay_links FROM native_archives WHERE kind='match'
), claims AS (
  SELECT *,CASE WHEN claimed_name IS NOT NULL AND ((c='AI')<>(r='AI'))
                  AND original::json->>'guestExpiresAt' IS NOT NULL AND original::json->>'room' IS NULL
    THEN jsonb_set(jsonb_set(original::jsonb - 'guestExpiresAt',
         ARRAY['seats',CASE WHEN r='AI' THEN 'corp' ELSE 'runner' END,'name'], to_jsonb(claimed_name)),
         ARRAY['seats',CASE WHEN r='AI' THEN 'corp' ELSE 'runner' END,'account'], 'true')::text
    ELSE original END AS claimed FROM recordings
), effective AS (
  SELECT *, CASE WHEN abandoned AND original::json->>'heist' IS NOT NULL
       THEN jsonb_set(claimed::jsonb,'{heistAbandoned}','true')::text ELSE claimed END AS data
    FROM claims
)
-- Only a guest claim can change the summary's name or deadlines.
SELECT id,c,r,data,CASE WHEN claimed_name IS NULL THEN original_summary
                         ELSE match_summary_for(id,c,r,data) END AS summary,
       puzzle_id,retained,reported,replay_links FROM effective;

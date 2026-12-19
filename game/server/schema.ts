// These SQL strings are the installed version 1 migration. Add new migrations
// in initialize.ts so running deployments can verify their recorded checksums.
export const originalGameSchema = `
  CREATE TABLE IF NOT EXISTS rooms(id text PRIMARY KEY, data text NOT NULL);
  CREATE TABLE IF NOT EXISTS matches(id text PRIMARY KEY, c text NOT NULL, r text NOT NULL, data text NOT NULL);
  CREATE INDEX IF NOT EXISTS matches_c ON matches(c);
  CREATE INDEX IF NOT EXISTS matches_r ON matches(r);
  CREATE TABLE IF NOT EXISTS steps(
    id text, rev integer, parent integer NOT NULL, side text, key text, frame bytea NOT NULL,
    PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS decisions(
    id text, rev integer, turn integer, phase text, label text, memory text, PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS receipts(
    owner text, id text, hash text NOT NULL, result text NOT NULL, PRIMARY KEY(owner,id)
  );
`

export const accountSchema = `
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
`

// NULL identifies fixed 30-day sessions, including inserts by older replicas.
export const sessionSignInSchema = `
  ALTER TABLE sessions ADD COLUMN IF NOT EXISTS signed_in_at timestamptz;
`

// Append-only. The init container prepares the table but never publishes
// a release. Old replicas can keep reading and writing games uninterrupted.
export const releaseSchema = `
CREATE TABLE game_releases (
  number bigint PRIMARY KEY CHECK (number > 0),
  commit_sha text NOT NULL,
  notes jsonb NOT NULL,
  first_live timestamptz NOT NULL DEFAULT now()
)`

// Migration 6. Read the original cumulative lists in one statement, so
// each build loses only bullets already present in the preceding snapshot.
// Older binaries can still insert rows without a notes_id.
export const releaseHistorySchema = `
  ALTER TABLE game_releases ADD COLUMN notes_id text UNIQUE;
  WITH snapshots AS (
    SELECT number, notes, lag(notes->'changes', 1, '[]'::jsonb) OVER (ORDER BY number) AS previous
    FROM game_releases
  ), additions AS (
    SELECT number, notes, to_jsonb(ARRAY(
      SELECT bullet FROM jsonb_array_elements_text(notes->'changes') WITH ORDINALITY AS items(bullet, pos)
      WHERE NOT (previous ? bullet)
      GROUP BY bullet ORDER BY min(pos)
    )) AS changes
    FROM snapshots
  ), corrected AS (
    SELECT number, notes || jsonb_build_object(
      'changes', changes,
      'title', CASE WHEN changes = '[]'::jsonb THEN '' ELSE notes->>'title' END
    ) AS notes FROM additions
  )
  UPDATE game_releases r SET notes = corrected.notes FROM corrected
  WHERE r.number = corrected.number AND r.notes IS DISTINCT FROM corrected.notes;
`

// Migration 11. A build can publish several changes. Keep notes_id for
// older replicas and preserve every release exactly as it was served.
export const releaseChangesSchema = `
  CREATE TABLE game_release_changes (
    change_id text PRIMARY KEY,
    number bigint NOT NULL REFERENCES game_releases(number)
  );
  INSERT INTO game_release_changes(change_id, number)
    SELECT notes_id, number FROM game_releases WHERE notes_id IS NOT NULL;
`

// Keep opt-outs independent of the profile JSON. During a rolling update
// an older writer can replace the entire JSON document with fields it knows.
export const replaySharingSchema = `
  ALTER TABLE accounts ADD COLUMN IF NOT EXISTS auto_share_replay boolean;
`

export const timingDefaultsSchema = `
  ALTER TABLE accounts ADD COLUMN IF NOT EXISTS timing_defaults jsonb;
`

export const roomDefaultsSchema = `
  ALTER TABLE accounts ADD COLUMN IF NOT EXISTS room_defaults jsonb;
`

export const joinPushSchema = `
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
`

// Existing rows with an email were verified by the signed Access gateway.
// Preserve their IDs, credentials and the original browser save namespace.
// Standalone accounts() can prepare these objects before adopting the ledger.
export const emailSchema = `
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
`

// Standalone games can install this before the first replicated deployment.
export const bugReportSchema = `
  CREATE TABLE IF NOT EXISTS bug_reports (
    id text PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz,
    reporter text NOT NULL,
    description text NOT NULL,
    context jsonb NOT NULL
  );
  CREATE INDEX IF NOT EXISTS bug_reports_quota ON bug_reports(reporter,created_at);
`

// Identical AI checkpoints reference the original full value on their branch.
// Defaults keep older writers working during rollout. Legacy receipts age
// from migration time, subject to the same per-owner cap as fresh writes.
export const storageUpgradeSchema = `
  ALTER TABLE decisions ADD COLUMN IF NOT EXISTS memory_rev integer;
  ALTER TABLE receipts ADD COLUMN IF NOT EXISTS created_at timestamptz NOT NULL DEFAULT now();
  CREATE INDEX IF NOT EXISTS receipts_expiry ON receipts(created_at);
  CREATE INDEX IF NOT EXISTS receipts_recent ON receipts(owner,created_at DESC);
`
export const reportPathSchema = `
  ALTER TABLE steps ADD COLUMN IF NOT EXISTS reported boolean;
`
// Replicas need the same private credential for live menus, even when the
// deal seed is public. Never copy this key into match records or replays.
export const choiceSigningSchema = `
  CREATE TABLE IF NOT EXISTS choice_signing (
    id boolean PRIMARY KEY CHECK (id), secret bytea NOT NULL CHECK (octet_length(secret) = 32)
  );
`

// Standalone schemas bypass the migration seed callback. Their key has
// two independent random UUIDs (244 bits), stable over repeated installs.
export const standaloneSigningSchema = choiceSigningSchema + `
  INSERT INTO choice_signing(id,secret)
    VALUES (true,uuid_send(gen_random_uuid()) || uuid_send(gen_random_uuid()))
    ON CONFLICT DO NOTHING;
`

export const attemptSchema = `
  ALTER TABLE account_attempts ADD COLUMN IF NOT EXISTS pool text NOT NULL DEFAULT 'account';
`

// Part of the installed migration 2 checksum. Current builds keep no browser assets here.
export const legacyBundleSchema = `
CREATE TABLE release_bundles (
  path text NOT NULL CHECK (path IN ('/game.js', '/game.css')),
  hash text NOT NULL CHECK (hash ~ '^[0-9a-f]{64}$'),
  body bytea NOT NULL,
  last_release bigint NOT NULL CHECK (last_release >= 0),
  PRIMARY KEY (path, hash)
);
`

// Only the signed-in directory uses this table. Conversations between
// players live with the waiting room, then with the match.
export const lobbyChatSchema = `
  CREATE TABLE IF NOT EXISTS lobby_messages (
    n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    owner text NOT NULL,
    text text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
  );
`

// The runtime can update profiles and rename accounts, but only the
// operator can promote a player. A missing membership means player.
export const adminSchema = `
  CREATE TABLE IF NOT EXISTS admin_accounts (
    owner text PRIMARY KEY REFERENCES accounts(owner) ON DELETE CASCADE
  );
  -- Earlier initializers reject extra grants on bug_reports during rollback.
  -- Keep the admin read and close privileges on this updatable view.
  CREATE OR REPLACE VIEW admin_reports AS
    SELECT id, created_at, resolved_at, reporter, description, context FROM bug_reports;
  CREATE INDEX IF NOT EXISTS bug_reports_inbox ON bug_reports ((resolved_at IS NOT NULL), created_at DESC, id DESC);

  -- Pin each pre-upgrade report's line. A rewind may have discarded
  -- the replay head while leaving the reported cursor intact.
  WITH RECURSIVE path AS (
    SELECT s.id, s.rev, s.parent FROM bug_reports b JOIN steps s
      ON s.id=b.context#>>'{position,match}' AND s.rev IN (
        (b.context#>>'{position,step}')::int, (b.context#>>'{position,revision}')::int
      )
      WHERE octet_length(s.frame)>0
    UNION
    SELECT s.id, s.rev, s.parent FROM steps s JOIN path p ON s.id=p.id AND s.rev=p.parent
  )
  UPDATE steps s SET reported=true FROM path p
    WHERE s.id=p.id AND s.rev=p.rev AND s.reported IS NOT TRUE AND octet_length(s.frame)>0;
`

export const puzzleCatalogSchema = `
CREATE TABLE IF NOT EXISTS puzzle_catalog (
  id text PRIMARY KEY,
  ordinal bigint GENERATED ALWAYS AS IDENTITY,
  definition jsonb NOT NULL CHECK ((definition->>'id' = id) IS TRUE)
);
`

// Only newly submitted reports enter the delivery queue. Keep the verified
// reply address until delivery, separately from the operator's report archive.
export const bugReportMailSchema = `
  CREATE TABLE IF NOT EXISTS bug_report_mail (
    report_id text PRIMARY KEY REFERENCES bug_reports(id) ON DELETE CASCADE,
    reply_to text,
    attempts integer NOT NULL DEFAULT 0,
    uncertain_since timestamptz,
    next_attempt timestamptz NOT NULL DEFAULT now()
  );
  CREATE INDEX IF NOT EXISTS bug_report_mail_due ON bug_report_mail(next_attempt, report_id);
`

// A save replaces only the draft. Removing access or deleting a draft
// must not invalidate an attempt already dealt to another player.
export const puzzleAuthorSchema = `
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
`

// Older servers also write matches during rollout. Derive the edition from
// the same metadata they already store, including on historical matches.
export const puzzleSocialSchema = `
  ALTER TABLE matches ADD COLUMN IF NOT EXISTS puzzle_id text GENERATED ALWAYS AS (data::json->>'puzzle') STORED;
  CREATE INDEX IF NOT EXISTS matches_puzzle ON matches (puzzle_id) WHERE puzzle_id IS NOT NULL;
  CREATE TABLE IF NOT EXISTS puzzle_comments (
    n bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    puzzle text NOT NULL,
    owner text NOT NULL REFERENCES accounts(owner) ON DELETE CASCADE,
    text text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
  );
  CREATE INDEX IF NOT EXISTS puzzle_comments_page ON puzzle_comments (puzzle, n DESC);
  CREATE INDEX IF NOT EXISTS puzzle_comments_owner ON puzzle_comments (owner, created_at);
`

// Keep only an edition-specific player key and totals when a game expires.
// Both the backfill and live writes use the same projection of a played game.
export const puzzleStatsSchema = `
  CREATE TABLE IF NOT EXISTS puzzle_stats (
    puzzle text NOT NULL,
    player bytea NOT NULL,
    solved boolean NOT NULL,
    rewinds bigint NOT NULL,
    restarts bigint NOT NULL,
    PRIMARY KEY (puzzle, player)
  );

  CREATE OR REPLACE FUNCTION puzzle_contribution(m matches) RETURNS SETOF puzzle_stats
  LANGUAGE sql STABLE ROWS 1 AS $$
    SELECT m.puzzle_id,
           sha256(convert_to(m.puzzle_id || ':' || CASE WHEN m.c = 'AI' THEN m.r ELSE m.c END, 'UTF8')),
           coalesce(g.solved, false), coalesce(g."puzzleRewinds", 0), coalesce(g."puzzleRestarts", 0)
    FROM json_to_record(m.data::json) AS g(revision int, solved boolean, "puzzleRewinds" bigint, "puzzleRestarts" bigint)
    WHERE g.revision > 0 OR g.solved
  $$;

  CREATE OR REPLACE FUNCTION record_puzzle_stats() RETURNS trigger LANGUAGE plpgsql AS $$
  DECLARE
    played puzzle_stats;
    prior puzzle_stats;
  BEGIN
    SELECT * INTO played FROM puzzle_contribution(NEW);
    IF NOT FOUND THEN RETURN NULL; END IF;
    IF TG_OP = 'UPDATE' THEN
      SELECT * INTO prior FROM puzzle_contribution(OLD);
      IF played IS NOT DISTINCT FROM prior THEN RETURN NULL; END IF;
    END IF;
    INSERT INTO puzzle_stats VALUES (
      played.puzzle, played.player, played.solved,
      greatest(0, played.rewinds - coalesce(prior.rewinds, 0)),
      greatest(0, played.restarts - coalesce(prior.restarts, 0))
    ) ON CONFLICT (puzzle, player) DO UPDATE SET
      solved = puzzle_stats.solved OR excluded.solved,
      rewinds = puzzle_stats.rewinds + excluded.rewinds,
      restarts = puzzle_stats.restarts + excluded.restarts;
    RETURN NULL;
  END
  $$;

  -- Installing the trigger holds off concurrent writers until the backfill
  -- commits. It also covers older replicas during a rolling upgrade.
  CREATE OR REPLACE TRIGGER puzzle_stats_on_save AFTER INSERT OR UPDATE ON matches
    FOR EACH ROW WHEN (NEW.puzzle_id IS NOT NULL) EXECUTE FUNCTION record_puzzle_stats();
  INSERT INTO puzzle_stats
    SELECT s.puzzle, s.player, bool_or(s.solved), sum(s.rewinds), sum(s.restarts)
    FROM matches m CROSS JOIN LATERAL puzzle_contribution(m) s
    WHERE m.puzzle_id IS NOT NULL
    GROUP BY s.puzzle, s.player
    ON CONFLICT (puzzle, player) DO NOTHING;
`

// A missing row is private. Account saves and older writers cannot overwrite
// sharing consent. Keys belong to the account, never the display name.
export const playerCardSchema = `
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
`

// A retry must distinguish a missing request from an evicted receipt.
// Keep only a digest, including after a guest game or room disappears.
export const startGuardSchema = `
  CREATE TABLE IF NOT EXISTS game_start_guards (
    request text PRIMARY KEY,
    expires timestamptz NOT NULL DEFAULT (clock_timestamp() + interval '24 hours')
  );
  CREATE INDEX IF NOT EXISTS game_start_guards_expiry ON game_start_guards(expires);
`

// A guest keeps the same opaque owner on signup. Unlocks can outlive
// every match and replay, and cannot be overwritten by profile writers.
export const playerRewardsSchema = `
  CREATE TABLE IF NOT EXISTS player_rewards (
    owner text NOT NULL,
    id text NOT NULL,
    PRIMARY KEY (owner, id)
  );
`

// Keep common filters and expiry deadlines in one unindexed column.
const matchSummaryFunction = `
  DO $migration$ BEGIN
    IF to_regtype('match_summary') IS NULL THEN
      CREATE TYPE match_summary AS (
        at bigint, activity bigint, guest_expires bigint, open_expires bigint, replay_expires bigint,
        finished boolean, pruned boolean, missing_totals boolean, has_room boolean,
        kind text, search text
      );
    END IF;
  END $migration$;

  -- Cache the projection query plan across saves on each writer connection.
  CREATE OR REPLACE FUNCTION match_summary_for(id text, c text, r text, data text)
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
`

// Retain the exact checksum of the original v25 for databases that already
// have a stored generated column. Never run this rewrite on an upgrade.
export const generatedMatchSummarySchema = matchSummaryFunction + `
  ALTER TABLE matches ADD COLUMN IF NOT EXISTS summary match_summary
    GENERATED ALWAYS AS (match_summary_for(id,c,r,data)) STORED;
`

export const matchSummaryFunctions = matchSummaryFunction + `
  CREATE OR REPLACE FUNCTION record_match_summary() RETURNS trigger LANGUAGE plpgsql AS $$
  BEGIN
    NEW.summary := match_summary_for(NEW.id, NEW.c, NEW.r, NEW.data);
    RETURN NEW;
  END
  $$;
`

export const installMatchSummary = `
  DO $install$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_attribute
                   WHERE attrelid='matches'::regclass AND attname='summary' AND NOT attisdropped) THEN
      LOCK TABLE matches IN ACCESS EXCLUSIVE MODE NOWAIT;
      ALTER TABLE matches ADD COLUMN summary match_summary;
      CREATE TRIGGER record_match_summary BEFORE INSERT OR UPDATE ON matches
        FOR EACH ROW EXECUTE FUNCTION record_match_summary();
    END IF;
  END $install$;
`

export const matchSummarySchema = matchSummaryFunctions + installMatchSummary

export const gameSchema = originalGameSchema + storageUpgradeSchema + reportPathSchema + standaloneSigningSchema + matchSummarySchema

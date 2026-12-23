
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

  CREATE OR REPLACE FUNCTION record_match_summary() RETURNS trigger LANGUAGE plpgsql AS $$
  BEGIN
    NEW.summary := match_summary_for(NEW.id, NEW.c, NEW.r, NEW.data);
    RETURN NEW;
  END
  $$;

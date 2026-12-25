-- Online migration from 29. Install the write path before filling old rows.
-- Rollback writers and changes without a new move (claims, renames, expiry)
-- must produce exactly the same directory metadata as a regular save.
CREATE FUNCTION summarize_native_match() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE projected record;
BEGIN
  SELECT g.at, coalesce(g."lastActiveAt",g.at), g."guestExpiresAt",
    CASE WHEN g.winner IS NULL THEN g."openExpiresAt" END,
    CASE WHEN g.winner IS NOT NULL THEN g."replayExpiresAt" END,
    g.winner IS NOT NULL, g."replayExpired" IS TRUE,
    g.winner IS NOT NULL AND g."replayExpired" IS NOT TRUE AND
      (g.scorecard->'branch' IS DISTINCT FROM g.branch
       OR jsonb_typeof(g.scorecard->'totals') IS DISTINCT FROM 'object'),
    g.room IS NOT NULL,
    CASE WHEN g.room IS NULL AND 'AI' IN (g.seats#>>'{corp,owner}',g.seats#>>'{runner,owner}') THEN 'solo'
         WHEN g.room IS NOT NULL AND g.listed IS NOT TRUE AND g."publicSeats" IS NOT TRUE THEN 'private'
         ELSE 'public' END,
    concat_ws(' ',NEW.id,g.title,'@' || (g.seats#>>'{corp,name}'),'@' || (g.seats#>>'{runner,name}'))
  INTO projected FROM jsonb_to_record(NEW.data) AS g(
    at bigint, "lastActiveAt" bigint, title text, seats jsonb, winner text, room text,
    listed boolean, "publicSeats" boolean, "guestExpiresAt" bigint, "openExpiresAt" bigint,
    "replayExpired" boolean, "replayExpiresAt" bigint, scorecard jsonb, branch jsonb);
  NEW.summary := projected;
  RETURN NEW;
END
$$;

-- Adding a nullable column without a default avoids a table rewrite under
-- ACCESS EXCLUSIVE. Leave existing readers and writers running on contention.
SET LOCAL lock_timeout = '150ms';
ALTER TABLE native_matches ADD COLUMN summary match_summary;
CREATE TRIGGER native_match_summary BEFORE INSERT OR UPDATE ON native_matches
  FOR EACH ROW EXECUTE FUNCTION summarize_native_match();

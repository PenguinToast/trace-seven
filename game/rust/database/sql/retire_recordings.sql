-- The owner has checked the independent verification fingerprint with all
-- writers fenced and the originals locked. Keep facts, mutable annotations
-- and the projection separate. No write can repoint a seat or change a tape.
ALTER TABLE native_archives
  -- Project once per write. Otherwise a single list query can decompress
  -- the original and rebuild its summary once per field per candidate.
  ADD COLUMN c text GENERATED ALWAYS AS (metadata->>'c') STORED,
  ADD COLUMN r text GENERATED ALWAYS AS (metadata->>'r') STORED,
  ADD COLUMN puzzle_id text GENERATED ALWAYS AS (
    CASE WHEN kind='match' THEN (metadata->>'data')::json->>'puzzle' END) STORED,
  ADD COLUMN original_summary match_summary GENERATED ALWAYS AS (
    CASE WHEN kind='match' THEN match_summary_for(id,metadata->>'c',metadata->>'r',metadata->>'data') END) STORED,
  ADD COLUMN retained integer[] NOT NULL DEFAULT '{}',
  ADD COLUMN reported integer[] NOT NULL DEFAULT '{}',
  ADD COLUMN claimed_name text,
  -- NULL reads the signed grants. A revocation keeps a branch-scoped
  -- object even when no links remain, so the original cannot reappear.
  ADD COLUMN replay_links jsonb CHECK (replay_links IS NULL OR (
    kind='match' AND jsonb_typeof(replay_links)='object'
    AND jsonb_typeof(replay_links->'branch')='number'
  ) IS TRUE),
  ADD COLUMN abandoned boolean NOT NULL DEFAULT false;
UPDATE native_archives a SET
  retained=coalesce(t.retained,'{}'), reported=coalesce(t.reported,'{}')
FROM (
  SELECT id,array_agg(rev ORDER BY rev) FILTER (WHERE octet_length(frame)>0) AS retained,
    array_agg(rev ORDER BY rev) FILTER (WHERE reported) AS reported
  FROM steps GROUP BY id
) t WHERE a.kind='match' AND a.id=t.id;

CREATE INDEX archive_corp ON native_archives (c) WHERE kind='match';
CREATE INDEX archive_runner ON native_archives (r) WHERE kind='match';
CREATE INDEX archive_puzzle ON native_archives (puzzle_id) WHERE kind='match';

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

-- Never subtract a historical contribution from the shared counters. Any
-- unexpected external dependency aborts this entire transaction.
DROP TABLE puzzle_snapshots RESTRICT;
DROP TRIGGER IF EXISTS puzzle_stats_on_save ON matches;
DROP FUNCTION record_puzzle_stats() RESTRICT;
DROP FUNCTION puzzle_contribution(matches) RESTRICT;
DROP TRIGGER IF EXISTS record_match_summary ON matches;
DROP FUNCTION record_match_summary() RESTRICT;
DROP TABLE steps, decisions, rooms, matches RESTRICT;

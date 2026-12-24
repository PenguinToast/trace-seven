-- Schema 29. Verify archives first on the same stationary database.
-- No user identities, attempt IDs, access keys or comments leave the query.
-- Stream directly to "trace7-server puzzle check-community". The definitions
-- include unpublished positions, author text and solutions. Do not log them.
BEGIN READ ONLY;
SET LOCAL row_security = off;
WITH live AS (
    -- Community attempts pin the author alongside the definition. Official
    -- puzzles omit the author. Pruned histories keep only the edition ID.
    SELECT id, CASE WHEN jsonb_typeof(data->'puzzleAuthor') = 'string'
                    THEN data->'puzzleDefinition' END AS definition
    FROM native_matches
    WHERE data->>'puzzle' ~ '^user-[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$'
      AND (data->>'replayExpired' IS DISTINCT FROM 'true' OR data ? 'puzzleDefinition')
), archived AS (
    -- The signed snapshot retains the original JSON as text, even after
    -- the author changes or withdraws the publication.
    SELECT id, (metadata#>>'{puzzle,definition}')::jsonb AS definition
    FROM native_archives
    WHERE kind = 'match' AND metadata->'puzzle' <> 'null'::jsonb
)
SELECT jsonb_build_object('source', source, 'definition', definition)
FROM (
    SELECT 'draft' AS source, definition FROM puzzle_drafts
    UNION ALL
    SELECT 'published', published FROM puzzle_drafts WHERE published IS NOT NULL
    UNION ALL
    -- A copied attempt can exist in both stores. Keep one row per attempt.
    -- A missing or conflicting definition yields null, which fails the audit.
    SELECT 'snapshot', CASE
        WHEN archived.id IS NULL THEN live.definition
        WHEN live.id IS NULL OR live.definition = archived.definition THEN archived.definition
    END
    FROM live FULL JOIN archived USING (id)
) AS community;
COMMIT;

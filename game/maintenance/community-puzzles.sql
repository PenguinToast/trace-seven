-- One snapshot, with no user identities, attempt IDs, access keys or comments.
-- Stream directly to "trace7-server puzzle check-community". The definitions
-- include unpublished positions, author text and solutions. Do not log them.
BEGIN READ ONLY;
SELECT jsonb_build_object('source', source, 'definition', definition)
FROM (
    SELECT 'draft' AS source, definition FROM puzzle_drafts
    UNION ALL
    SELECT 'published', published FROM puzzle_drafts WHERE published IS NOT NULL
    UNION ALL
    SELECT 'snapshot', definition FROM puzzle_snapshots
) AS community;
COMMIT;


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

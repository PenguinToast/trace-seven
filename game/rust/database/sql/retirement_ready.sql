-- Conversion and recovery were verified against the same evidence digest.
-- Recheck relational integrity while holding the offline writer lease. A
-- copied game can advance after conversion and before the final drain.
WITH originals(kind,id) AS (
  SELECT 'match',id FROM matches UNION ALL SELECT 'room',id FROM rooms
), cutoff(at) AS (SELECT (extract(epoch FROM now())*1000)::bigint)
SELECT EXISTS(SELECT FROM native_bootstrap WHERE task='rooms')
  AND NOT EXISTS (
    SELECT FROM originals o FULL JOIN native_archives a USING(kind,id)
    WHERE o.id IS NULL OR a.id IS NULL OR octet_length(a.payload)<36
  )
  AND NOT EXISTS (SELECT FROM steps s WHERE NOT EXISTS (SELECT FROM matches m WHERE s.id=m.id))
  AND NOT EXISTS (SELECT FROM decisions d WHERE NOT EXISTS (SELECT FROM matches m WHERE d.id=m.id))
  AND NOT EXISTS (SELECT FROM puzzle_snapshots p WHERE NOT EXISTS (SELECT FROM matches m WHERE p.match_id=m.id))
  AND NOT EXISTS (
    SELECT FROM rooms r JOIN native_archives a ON a.kind='room' AND a.id=r.id
    WHERE r.data IS DISTINCT FROM a.metadata->>'data'
  )
  AND NOT EXISTS (
    SELECT FROM matches m JOIN native_archives a ON a.id=m.id AND a.kind='match'
    LEFT JOIN puzzle_snapshots p ON m.id=p.match_id CROSS JOIN cutoff t
    WHERE m.c IS DISTINCT FROM a.metadata->>'c' OR m.r IS DISTINCT FROM a.metadata->>'r'
      OR m.data IS DISTINCT FROM a.metadata->>'data'
      OR p.author IS DISTINCT FROM a.metadata#>>'{puzzle,author}'
      OR p.definition::text IS DISTINCT FROM a.metadata#>>'{puzzle,definition}'
      OR m.summary IS DISTINCT FROM match_summary_for(m.id,m.c,m.r,m.data)
      OR m.puzzle_id IS DISTINCT FROM m.data::json->>'puzzle'
      OR (NOT (m.summary).finished AND NOT (m.summary).pruned
        AND coalesce((m.summary).guest_expires>t.at,true)
        AND coalesce((m.summary).open_expires>t.at,true)
        AND coalesce((m.summary).replay_expires>t.at,true)
        AND m.data::json->>'heistAbandoned' IS DISTINCT FROM 'true'
        AND NOT EXISTS (
          SELECT FROM native_matches n
          WHERE n.id=m.id AND n.id=n.data->>'id'
            AND m.c<>m.r AND m.c<>'' AND m.r<>''
            AND m.c=n.data#>>'{seats,corp,owner}' AND m.r=n.data#>>'{seats,runner,owner}'
            AND n.owners @> array_remove(ARRAY[m.c,m.r],'AI')
            AND cardinality(n.owners)=cardinality(array_remove(ARRAY[m.c,m.r],'AI'))
            AND (
              -- Honor a finished replay pruned since import. An active save
              -- must name a real, retained native checkpoint.
              (n.data->>'winner' IS NOT NULL AND n.data->>'replayExpired'='true')
              OR EXISTS (
                SELECT FROM native_steps s WHERE s.id=n.id AND s.rev=(n.data->>'head')::integer
                  AND s.rev BETWEEN 0 AND (n.data->>'revision')::integer
                  AND octet_length(s.frame)>0
              )
            )
        ))
  )

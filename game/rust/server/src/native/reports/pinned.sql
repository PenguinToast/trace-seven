-- The active importer copies the current ancestry only. An older report
-- can name a different fork. Bind it to the same deal and both seats,
-- and never substitute a recording for an existing native step.
SELECT m.data::json->>'version' AS version,
       least((m.summary).guest_expires, (m.summary).open_expires,
             (m.summary).replay_expires) AS expires,
       CASE WHEN octet_length(h.frame)>0 THEN d.step ELSE d.rev END AS head
FROM matches m
JOIN steps s ON s.id=m.id AND s.rev=d.rev AND s.reported AND octet_length(s.frame)>0
LEFT JOIN steps h ON h.id=m.id AND h.rev=d.step
WHERE m.id=n.id AND m.id=m.data::json->>'id' AND n.id=n.data->>'id'
  AND NOT (m.summary).finished AND NOT (m.summary).pruned
  AND coalesce((m.summary).guest_expires>d.checked_at,true)
  AND coalesce((m.summary).open_expires>d.checked_at,true)
  AND coalesce((m.summary).replay_expires>d.checked_at,true)
  AND (m.summary).at=(n.data->>'at')::bigint
  AND json_typeof(m.data::json->'version')='string'
  AND m.data::json->>'seed'=n.data->>'seed' AND n.data->>'seed'<>''
  AND m.data::json->>'room' IS NOT DISTINCT FROM n.data->>'room'
  AND m.c<>m.r AND m.c<>'' AND m.r<>''
  AND m.c=m.data::json#>>'{seats,corp,owner}' AND m.r=m.data::json#>>'{seats,runner,owner}'
  AND m.c=n.data#>>'{seats,corp,owner}' AND m.r=n.data#>>'{seats,runner,owner}'
  AND n.owners @> array_remove(ARRAY[m.c,m.r],'AI')
  AND cardinality(n.owners)=cardinality(array_remove(ARRAY[m.c,m.r],'AI'))
  AND d.rev BETWEEN 0 AND d.step AND d.step<=(m.data::json->>'revision')::int
  AND (m.data::json->>'revision')::int<(n.data->>'revision')::int
  AND d.branch>=0 AND d.branch<(m.data::json->>'branch')::int
  AND (m.data::json->>'branch')::int<=(n.data->>'branch')::int
  AND (coalesce(octet_length(h.frame),0)=0 OR h.reported)
  AND EXISTS (SELECT FROM native_steps x WHERE x.id=n.id
              AND x.rev=(m.data::json->>'head')::int AND octet_length(x.frame)>0)
  AND NOT EXISTS (SELECT FROM native_steps x WHERE x.id=n.id
                  AND (x.rev=d.step OR (x.rev=d.rev AND octet_length(x.frame)=0)))

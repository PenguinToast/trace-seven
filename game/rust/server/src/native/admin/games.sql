-- The complete archive includes games transferred to native play. Prefer the current game
-- even when the new game expires or no longer matches the selected filter.
WITH player AS (
  SELECT a.owner,a.username,admins.owner IS NOT NULL AS admin,
         floor(extract(epoch FROM a.created)*1000)::bigint AS created
  FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner
  WHERE $2::text IS NOT NULL AND encode(sha256(convert_to('admin-user:' || a.owner,'UTF8')),'hex')=$2
), games AS (
  SELECT m.id,false AS native,m.summary
  FROM archived_matches m
  WHERE ($2 IS NULL OR m.c=(SELECT owner FROM player) OR m.r=(SELECT owner FROM player))
    AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
  UNION ALL
  SELECT n.id,true AS native,n.summary FROM native_matches n
  WHERE $2 IS NULL OR n.owners @> ARRAY[(SELECT owner FROM player)]
), eligible AS (
  SELECT id,native,g.at,g.activity,g.finished,g.kind,g.search,
         g.finished AND (g.pruned OR coalesce(g.replay_expires<=$6,false)) AS expired
  FROM games CROSS JOIN LATERAL (SELECT (games.summary).*) g
  WHERE coalesce(g.guest_expires>$6,true) AND coalesce(g.open_expires>$6,true)
), candidates AS MATERIALIZED (
  SELECT id,native,at,activity,kind,expired,
    ($3::text IS NULL OR finished=($3='finished'))
    AND ($7='' OR kind=$7) AND ($8::bigint IS NULL OR activity>$8)
    AND ($4='' OR strpos(lower(search),lower($4))>0) AS hit
  FROM eligible WHERE at<=$5 AND ($2 IS NOT NULL OR NOT expired)
), {pagination}
SELECT b.page,b.total,b.available AS games,a.*,c.owner AS corp,r.owner AS runner,
  CASE WHEN p.id IS NOT NULL THEN jsonb_strip_nulls(jsonb_build_object(
    'id',p.id,'title',d.title,'at',p.at,'lastActiveAt',p.activity,
    'revision',d.revision,'branch',d.branch,'winner',d.winner,'reason',d.reason,
    'corp',d.seats#>>'{corp,name}','runner',d.seats#>>'{runner,name}',
    'solo',p.kind='solo','private',p.kind='private','expired',p.expired)) END AS game
FROM bounds b LEFT JOIN player a ON true LEFT JOIN chosen p ON true
-- Keep full documents behind the page limit. A flattened join can expand
-- the archive view for every recording, even on an entirely native page.
LEFT JOIN LATERAL (
  SELECT data FROM native_matches WHERE p.native AND id=p.id LIMIT 1
) n ON true
LEFT JOIN LATERAL (
  SELECT c,r,data FROM archived_matches WHERE NOT p.native AND id=p.id LIMIT 1
) m ON true
LEFT JOIN LATERAL json_to_record(coalesce(n.data::json,m.data::json)) AS d(
  title text,revision int,branch int,winner text,reason text,seats json) ON true
LEFT JOIN accounts c ON c.owner=coalesce(m.c,d.seats#>>'{corp,owner}')
LEFT JOIN accounts r ON r.owner=coalesce(m.r,d.seats#>>'{runner,owner}')
ORDER BY {order}

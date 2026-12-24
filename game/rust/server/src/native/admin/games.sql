-- The complete archive includes games transferred to native play. Prefer the current game
-- even when the new game expires or no longer matches the selected filter.
WITH player AS (
  SELECT a.owner,a.username,admins.owner IS NOT NULL AS admin,
         floor(extract(epoch FROM a.created)*1000)::bigint AS created
  FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner
  WHERE $2::text IS NOT NULL AND encode(sha256(convert_to('admin-user:' || a.owner,'UTF8')),'hex')=$2
), games AS (
  SELECT m.id,false AS native,g.at,g.activity,g.finished,g.kind,g.search,
         g.finished AND (g.pruned OR coalesce(g.replay_expires<=$6,false)) AS expired
  FROM archived_matches m CROSS JOIN LATERAL (SELECT (m.summary).*) g
  WHERE ($2 IS NULL OR m.c=(SELECT owner FROM player) OR m.r=(SELECT owner FROM player))
    AND coalesce(g.guest_expires>$6,true) AND coalesce(g.open_expires>$6,true)
    AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id)
  UNION ALL
  SELECT n.id,true AS native,d.at,coalesce(d."lastActiveAt",d.at),d.winner IS NOT NULL,
    CASE WHEN d.room IS NULL AND 'AI' IN (d.seats#>>'{corp,owner}',d.seats#>>'{runner,owner}') THEN 'solo'
         WHEN d.room IS NOT NULL AND d.listed IS NOT TRUE AND d."publicSeats" IS NOT TRUE THEN 'private'
         ELSE 'public' END,
    concat_ws(' ',n.id,d.title,'@' || (d.seats#>>'{corp,name}'),'@' || (d.seats#>>'{runner,name}')),
    d.winner IS NOT NULL AND (d."replayExpired" IS TRUE OR coalesce(d."replayExpiresAt"<=$6,false))
  FROM native_matches n CROSS JOIN LATERAL jsonb_to_record(n.data) AS d(
      at bigint, "lastActiveAt" bigint, title text, seats jsonb, winner text, room text,
      listed boolean, "publicSeats" boolean, "guestExpiresAt" bigint, "openExpiresAt" bigint,
      "replayExpired" boolean, "replayExpiresAt" bigint)
  WHERE ($2 IS NULL OR n.owners @> ARRAY[(SELECT owner FROM player)])
    AND coalesce(d."guestExpiresAt">$6,true)
    AND (d.winner IS NOT NULL OR coalesce(d."openExpiresAt">$6,true))
), candidates AS MATERIALIZED (
  SELECT id,native,at,activity,kind,expired,
    ($3::text IS NULL OR finished=($3='finished'))
    AND ($7='' OR kind=$7) AND ($8::bigint IS NULL OR activity>$8)
    AND ($4='' OR strpos(lower(search),lower($4))>0) AS hit
  FROM games WHERE at<=$5 AND ($2 IS NOT NULL OR NOT expired)
), {pagination}
SELECT b.page,b.total,b.available AS games,a.*,c.owner AS corp,r.owner AS runner,
  CASE WHEN p.id IS NOT NULL THEN jsonb_strip_nulls(jsonb_build_object(
    'id',p.id,'title',d.title,'at',p.at,'lastActiveAt',p.activity,
    'revision',d.revision,'branch',d.branch,'winner',d.winner,'reason',d.reason,
    'corp',d.seats#>>'{corp,name}','runner',d.seats#>>'{runner,name}',
    'solo',p.kind='solo','private',p.kind='private','expired',p.expired)) END AS game
FROM bounds b LEFT JOIN player a ON true LEFT JOIN chosen p ON true
LEFT JOIN native_matches n ON p.native AND n.id=p.id
LEFT JOIN archived_matches m ON NOT p.native AND m.id=p.id
LEFT JOIN LATERAL json_to_record(coalesce(n.data::json,m.data::json)) AS d(
  title text,revision int,branch int,winner text,reason text,seats json) ON true
LEFT JOIN accounts c ON c.owner=coalesce(m.c,d.seats#>>'{corp,owner}')
LEFT JOIN accounts r ON r.owner=coalesce(m.r,d.seats#>>'{runner,owner}')
ORDER BY {order}

-- Page the accounts first. Only the selected accounts need game counts.
WITH candidates AS MATERIALIZED (
  SELECT a.owner AS id, a.created AS at, lower(a.username) AS name,
    admins.owner IS NOT NULL AS admin,
    ($6='' OR (admins.owner IS NOT NULL)=($6='admin'))
      AND strpos(lower('@' || a.username),lower($2))>0 AS hit
  FROM accounts a LEFT JOIN admin_accounts admins ON admins.owner=a.owner
  WHERE a.created < to_timestamp($3::bigint / 1000.0)
), {pagination}
SELECT b.page,b.total,a.owner,a.username,p.admin,
  floor(extract(epoch FROM a.created)*1000)::bigint AS created,
  (SELECT count(*) FROM archived_matches m WHERE (m.c=a.owner OR m.r=a.owner)
    AND (m.summary).at<=$4 AND coalesce((m.summary).guest_expires>$5,true)
    AND coalesce((m.summary).open_expires>$5,true)
    AND NOT EXISTS (SELECT FROM native_matches n WHERE n.id=m.id))
  + (SELECT count(*) FROM native_matches n WHERE n.owners @> ARRAY[a.owner]
    AND (n.data->>'at')::bigint<=$4
    AND coalesce((n.data->>'guestExpiresAt')::bigint>$5,true)
    AND (n.data->>'winner' IS NOT NULL OR coalesce((n.data->>'openExpiresAt')::bigint>$5,true))) AS games
FROM chosen p JOIN accounts a ON a.owner=p.id
CROSS JOIN bounds b ORDER BY {order}

-- Only the page selected by the literal sort order needs recording joins.
-- Never send a report's owner digest, match document or recording bytes.
WITH candidates AS MATERIALIZED (
  SELECT b.id, b.created_at AS at, a.username, true AS hit,
         encode(sha256(convert_to('admin-user:' || a.owner,'UTF8')),'hex') AS user_key
  FROM admin_reports b LEFT JOIN accounts a
    ON encode(sha256(convert_to('bug-report:' || a.owner,'UTF8')),'hex')=b.reporter
  WHERE (b.resolved_at IS NOT NULL)=$3
    AND b.created_at<to_timestamp($4::bigint / 1000.0)
    AND (NOT $3 OR b.resolved_at<to_timestamp($4::bigint / 1000.0))
    AND ($5='' OR (b.context#>>'{position,match}' IS NOT NULL)=($5='match'))
    AND ($2='' OR strpos(lower(concat_ws(' ',b.id,b.description,'@' || a.username,
      b.context->>'page',b.context#>>'{position,match}')), lower($2))>0)
), {pagination}, details AS (
  SELECT p.id, p.at, p.username, p.user_key, b.description, b.resolved_at, b.context,
         b.context#>>'{position,match}' AS key,
         (b.context#>>'{position,step}')::int AS step,
         (b.context#>>'{position,branch}')::int AS branch, $6::bigint AS checked_at,
         coalesce(b.context#>>'{position,revision}',b.context#>>'{position,step}')::int AS rev
  FROM chosen p JOIN admin_reports b ON b.id=p.id
), linked AS (
  SELECT d.*, CASE
    WHEN n.id IS NOT NULL THEN CASE
      WHEN (n.data->>'guestExpiresAt')::bigint<=$6 OR (n.data->>'openExpiresAt')::bigint<=$6
        OR (n.data->>'replayExpiresAt')::bigint<=$6
        OR n.data->>'replayExpired'='true' THEN 'expired'
      WHEN n.data->>'winner' IS NULL THEN 'live'
      ELSE 'finished' END
    WHEN m.id IS NULL OR (m.summary).guest_expires<=$6 OR (m.summary).open_expires<=$6
      OR (m.summary).replay_expires<=$6 OR (m.summary).pruned THEN 'expired'
    WHEN (m.summary).finished THEN 'finished' ELSE 'live' END AS status,
    coalesce(octet_length(ns.frame)>0,octet_length(s.frame)>0,pin.head IS NOT NULL) AS retained
  FROM details d
  LEFT JOIN native_matches n ON n.id=d.key
  LEFT JOIN native_steps ns ON ns.id=n.id AND ns.rev=d.rev
  LEFT JOIN matches m ON n.id IS NULL AND m.id=d.key
  LEFT JOIN steps s ON s.id=m.id AND s.rev=d.rev
  LEFT JOIN LATERAL ({pinned_fork}) pin ON ns.id IS NULL
)
SELECT bounds.*, status, (status<>'expired' AND retained) AS recorded,
  jsonb_strip_nulls(jsonb_build_object(
    'id', id, 'description', description, 'context', context,
    'created', floor(extract(epoch FROM at)*1000)::bigint,
    'closed', floor(extract(epoch FROM resolved_at)*1000)::bigint,
    'user', user_key, 'reporter', username
  )) AS report
FROM linked p CROSS JOIN bounds
ORDER BY {order}

-- A standalone schema can be adopted without re-running retired DDL. Verify
-- all the shared stores and their keys before accepting that baseline. The
-- native tables, archive bytes, receipts and live key are verified separately.
WITH expected(tab, pk, fields) AS (VALUES
  ('accounts','owner','owner:text username:text password:text recovery:text profile:text version:int created:timestamptz email:text google_subject:text legacy_storage_name:text auto_share_replay:bool timing_defaults:jsonb room_defaults:jsonb'),
  ('sessions','token','token:text owner:text expires:timestamptz signed_in_at:timestamptz'),
  ('account_attempts','bucket','bucket:text expires:timestamptz attempts:int pool:text'),
  ('email_verifications','token','token:text email:text purpose:text owner:text google_subject:text expires:timestamptz'),
  ('admin_accounts','owner','owner:text'),
  ('choice_signing','id','id:bool secret:bytea'),
  ('join_push_keys','id','id:bool private_key:text'),
  ('join_push_devices','fingerprint','fingerprint:text session:text subscription:jsonb locale:text expires:timestamptz'),
  ('join_push_deliveries','id','id:uuid device:text room:text sender:text due:timestamptz attempts:int expires:timestamptz'),
  ('game_start_guards','request','request:text expires:timestamptz'),
  ('game_releases','number','number:bigint commit_sha:text notes:jsonb first_live:timestamptz notes_id:text'),
  ('game_release_changes','change_id','change_id:text number:bigint'),
  ('player_cards','owner','owner:text privacy:jsonb revision:int link_key:text'),
  ('player_rewards','owner,id','owner:text id:text'),
  ('lobby_messages','n','n:bigint owner:text text:text created_at:timestamptz'),
  ('puzzle_catalog','id','id:text ordinal:bigint definition:jsonb'),
  ('puzzle_drafts','id','id:text owner:text revision:int updated:timestamptz definition:jsonb edition:text published:jsonb published_at:timestamptz link_key:text'),
  ('puzzle_comments','n','n:bigint puzzle:text owner:text text:text created_at:timestamptz'),
  ('puzzle_stats','puzzle,player','puzzle:text player:bytea solved:bool rewinds:bigint restarts:bigint'),
  ('bug_reports','id','id:text created_at:timestamptz resolved_at:timestamptz reporter:text description:text context:jsonb'),
  ('bug_report_mail','report_id','report_id:text reply_to:text attempts:int uncertain_since:timestamptz next_attempt:timestamptz'),
  ('receipts','owner,id','created_at:timestamptz'),
  ('native_archives','kind,id','claimed_name:text c:text r:text puzzle_id:text original_summary:match_summary replay_links:jsonb'),
  ('admin_reports',NULL,'id:text created_at:timestamptz resolved_at:timestamptz reporter:text description:text context:jsonb'),
  ('archived_matches',NULL,'id:text c:text r:text data:text summary:match_summary puzzle_id:text retained:int[] reported:int[] replay_links:jsonb')
), relations AS (
  SELECT e.*,c.oid,c.relkind,c.relpersistence FROM expected e
  LEFT JOIN pg_class c ON c.oid=to_regclass(tab)
)
SELECT NOT EXISTS (
  SELECT FROM relations r WHERE r.oid IS NULL OR r.relpersistence<>'p'
    OR CASE WHEN r.pk IS NULL THEN r.relkind<>'v'
      ELSE r.relkind<>'r' OR NOT EXISTS (
        SELECT FROM pg_constraint k WHERE k.conrelid=r.oid AND k.contype='p'
          AND k.convalidated AND NOT k.condeferrable
          AND string_to_array(r.pk,',')=ARRAY(
            SELECT a.attname::text FROM unnest(k.conkey) WITH ORDINALITY key(col,i)
            JOIN pg_attribute a ON a.attrelid=r.oid AND a.attnum=key.col ORDER BY key.i
          )
      ) END
    OR EXISTS (
      SELECT FROM unnest(string_to_array(r.fields,' ')) f
      LEFT JOIN pg_attribute a ON a.attrelid=r.oid AND NOT a.attisdropped
        AND a.attname=split_part(f,':',1) AND a.atttypid=to_regtype(split_part(f,':',2))
      WHERE a.attnum IS NULL
    )
) AND NOT EXISTS (
  SELECT FROM pg_attribute WHERE attrelid=to_regclass('native_archives')
    AND attname='replay_links' AND NOT attisdropped AND (attnotnull OR atthasdef)
) AND NOT EXISTS (
  SELECT FROM pg_trigger WHERE tgrelid=to_regclass('archived_matches') AND NOT tgisinternal
) AND EXISTS (
  SELECT FROM pg_rewrite v JOIN pg_depend d ON d.objid=v.oid
  WHERE v.ev_class=to_regclass('archived_matches') AND d.classid='pg_rewrite'::regclass
    AND d.refclassid='pg_class'::regclass AND d.refobjid=to_regclass('native_archives')
) AND to_regprocedure('match_summary_for(text,text,text,text)') IS NOT NULL
  AND NOT EXISTS (
    SELECT FROM unnest(ARRAY['accounts_display_name','accounts_verified_email']) idx
    WHERE NOT EXISTS (SELECT FROM pg_index i WHERE i.indexrelid=to_regclass(idx)
      AND i.indrelid=to_regclass('accounts') AND i.indisvalid AND i.indisunique)
  )

-- Only the schema owner may publish the overlap between 28 and 29. A
-- partial restore or a writable marker must never qualify as a handoff.
SELECT EXISTS (
  SELECT FROM pg_class mark
  JOIN pg_class ledger ON ledger.oid=to_regclass('netrunner_migrations')
  WHERE mark.oid=to_regclass('trace7_archive_transition')
    AND mark.relnamespace=current_schema()::regnamespace
    AND mark.relowner=ledger.relowner AND mark.relkind='r'
    AND mark.relpersistence='p' AND NOT mark.relrowsecurity
    AND (current_user=pg_get_userbyid(mark.relowner)
      OR NOT (has_table_privilege(mark.oid,'DELETE,TRUNCATE,TRIGGER')
        OR has_any_column_privilege(mark.oid,'INSERT,UPDATE')))
    AND (SELECT count(*)=1 AND bool_and(ready IS TRUE AND checksum IS NOT DISTINCT FROM $1)
         FROM trace7_archive_transition)
    AND NOT EXISTS (
      SELECT FROM unnest(ARRAY['matches','steps','decisions','rooms','puzzle_snapshots',
                               'native_archives','archived_matches']) x
      WHERE NOT EXISTS (SELECT FROM pg_class c WHERE c.oid=to_regclass(x)
        AND c.relnamespace=mark.relnamespace AND c.relowner=mark.relowner
        AND c.relpersistence='p' AND c.relkind=CASE WHEN x='archived_matches' THEN 'v' ELSE 'r' END)
    )
    AND (SELECT count(*)=2 FROM pg_trigger t JOIN pg_proc p ON t.tgfoid=p.oid
         WHERE (t.tgrelid,t.tgname) IN (
           (to_regclass('matches'),'online_match_annotations'),
           (to_regclass('native_archives'),'online_archive_annotations'))
         AND t.tgenabled IN ('O','A') AND NOT t.tgisinternal AND t.tgtype=17
         AND p.oid=to_regprocedure('online_sync_annotations()')
         AND p.prosecdef AND p.proowner=mark.relowner AND p.pronamespace=mark.relnamespace)
)

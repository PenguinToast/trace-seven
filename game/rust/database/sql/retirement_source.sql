-- The evidence covers a closed set of fields. Reject extensions, hidden
-- rows, non-durable stores and unrecognized rewrites while the tables are
-- locked, even for a fresh install where there is no manifest to compare.
-- A trailing ! marks a field required to be NOT NULL.
WITH expected(tab, pk, fields) AS (VALUES
  ('rooms','id','id:text! data:text!'),
  ('matches','id','id:text! c:text! r:text! data:text! puzzle_id:text summary:match_summary'),
  ('steps','id,rev','id:text! rev:int! parent:int! side:text key:text frame:bytea! reported:bool'),
  ('decisions','id,rev','id:text! rev:int! turn:int phase:text label:text memory:text memory_rev:int'),
  ('puzzle_snapshots','match_id','match_id:text! definition:jsonb! author:text!'),
  ('native_archives','kind,id','kind:text! id:text! metadata:jsonb! payload:bytea!')
), stores AS (
  SELECT e.tab,e.pk,string_to_array(e.fields,' ') AS columns,c.oid,c.relkind,c.relpersistence,
         c.relrowsecurity,c.relforcerowsecurity
  FROM expected e LEFT JOIN pg_class c ON c.oid=to_regclass(e.tab)
    AND c.relnamespace=current_schema()::regnamespace
)
SELECT NOT EXISTS (
  SELECT FROM stores s
  WHERE s.oid IS NULL OR s.relkind<>'r' OR s.relpersistence<>'p'
    OR s.relrowsecurity OR s.relforcerowsecurity
    OR EXISTS (SELECT FROM pg_inherits WHERE inhrelid=s.oid OR inhparent=s.oid)
    OR EXISTS (SELECT FROM pg_rewrite WHERE ev_class=s.oid)
    OR EXISTS (
      SELECT FROM pg_trigger t WHERE t.tgrelid=s.oid AND NOT t.tgisinternal
        AND (s.tab<>'matches' OR t.tgname NOT IN ('record_match_summary','puzzle_stats_on_save'))
    )
    OR (SELECT count(*) FROM pg_attribute a
        WHERE a.attrelid=s.oid AND a.attnum>0 AND NOT a.attisdropped)<>cardinality(s.columns)
    OR EXISTS (
      SELECT FROM unnest(s.columns) field
      LEFT JOIN pg_attribute a ON a.attrelid=s.oid AND NOT a.attisdropped
        AND a.attname=split_part(field,':',1)
        AND a.atttypid=to_regtype(rtrim(split_part(field,':',2),'!'))
        AND (right(field,1)<>'!' OR a.attnotnull)
      WHERE a.attnum IS NULL
    )
    OR NOT EXISTS (
      SELECT FROM pg_constraint k WHERE k.conrelid=s.oid AND k.contype='p'
        AND k.convalidated AND NOT k.condeferrable
        AND string_to_array(s.pk,',')=ARRAY(
          SELECT a.attname::text FROM unnest(k.conkey) WITH ORDINALITY key(col,i)
          JOIN pg_attribute a ON a.attrelid=s.oid AND a.attnum=key.col ORDER BY key.i
        )
    )
) AND EXISTS (
  SELECT FROM pg_constraint k WHERE k.conrelid='puzzle_snapshots'::regclass
    AND k.contype='f' AND k.confrelid='matches'::regclass AND k.convalidated
    AND k.conkey=ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid=k.conrelid AND attname='match_id')]
    AND k.confkey=ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid=k.confrelid AND attname='id')]
) AND EXISTS (
  SELECT FROM pg_trigger t WHERE t.tgrelid='matches'::regclass AND t.tgname='puzzle_stats_on_save'
    AND t.tgenabled IN ('O','A') AND t.tgfoid=to_regprocedure('record_puzzle_stats()')
)

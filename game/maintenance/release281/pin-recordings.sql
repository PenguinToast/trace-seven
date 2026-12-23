-- One-time backfill for pre-pool, playback-only TypeScript recordings.
-- Populate only with hashes from the verified inventory. No save data in Git.
\set ON_ERROR_STOP on
\set VERBOSITY terse
\set QUIET on
\set AUTOCOMMIT on
SET search_path = public, pg_temp;
SET application_name = 'trace7-replay-catalog';
SET lock_timeout = '80ms';
SET statement_timeout = '6s';
CREATE TEMP TABLE catalog_pins(
    n integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    game text UNIQUE NOT NULL, original text NOT NULL, expected text NOT NULL,
    summary_hash text NOT NULL, version text NOT NULL, head integer NOT NULL,
    revision integer NOT NULL, branch integer NOT NULL,
    opening text NOT NULL, tip text NOT NULL,
    CHECK(head >= 0 AND head <= revision AND branch >= 0)
);
COPY pg_temp.catalog_pins(game,original,expected,summary_hash,version,head,revision,branch,opening,tip)
FROM STDIN WITH (DELIMITER '|');
-- VERIFIED_ROWS
\.
CREATE FUNCTION pg_temp.replay_digest(v text) RETURNS text LANGUAGE sql IMMUTABLE STRICT
    AS $$ SELECT encode(sha256(convert_to(v,'UTF8')),'hex') $$;
CREATE TEMP TABLE pin_targets AS
    SELECT p.n, m.id FROM public.matches m JOIN pg_temp.catalog_pins p
    ON p.game=pg_temp.replay_digest(m.id);
CREATE UNIQUE INDEX ON pg_temp.pin_targets(n);
CREATE TEMP TABLE pin_results(n integer PRIMARY KEY, outcome text NOT NULL);
CREATE FUNCTION pg_temp.pin_catalog(idx integer) RETURNS text LANGUAGE plpgsql AS $$
DECLARE
    p pg_temp.catalog_pins%ROWTYPE;
    target text;
    original_data text;
    header jsonb;
    desired text;
    saved record;
BEGIN
    SELECT * INTO STRICT p FROM pg_temp.catalog_pins WHERE n=idx;
    SELECT id INTO target FROM pg_temp.pin_targets WHERE n=idx;
    IF NOT FOUND THEN RETURN 'missing'; END IF;
    IF NOT pg_try_advisory_xact_lock(hashtext(current_schema() || ':compact'),hashtext(target))
       THEN RETURN 'busy'; END IF;
    SELECT m.data INTO original_data FROM public.matches m
     WHERE m.id=target AND (m.summary).finished AND NOT (m.summary).pruned
       AND (m.summary).replay_expires > floor(extract(epoch FROM clock_timestamp())*1000)::bigint
       AND pg_temp.replay_digest(m.summary::text)=p.summary_hash
     FOR UPDATE SKIP LOCKED;
    IF NOT FOUND THEN RETURN 'protected-or-busy'; END IF;
    IF pg_temp.replay_digest(original_data)=p.expected THEN RETURN 'already'; END IF;
    IF pg_temp.replay_digest(original_data)<>p.original OR right(original_data,1)<>'}'
       THEN RETURN 'changed'; END IF;
    header := original_data::jsonb;
    IF header ? 'cardPoolVersion' OR header->'playbackOnly' IS DISTINCT FROM 'true'::jsonb
       OR header->>'id' IS DISTINCT FROM target OR header->>'version' IS DISTINCT FROM p.version
       OR header->'head' IS DISTINCT FROM to_jsonb(p.head)
       OR header->'revision' IS DISTINCT FROM to_jsonb(p.revision)
       OR header->'branch' IS DISTINCT FROM to_jsonb(p.branch)
       OR coalesce(header->>'winner','') NOT IN ('corp','runner')
       OR header->'replayExpired'='true'::jsonb THEN RETURN 'protected'; END IF;
    IF NOT EXISTS (SELECT FROM public.steps s WHERE s.id=target AND s.rev=0
                   AND s.parent=-1 AND octet_length(s.frame)>0 AND encode(sha256(s.frame),'hex')=p.opening)
       OR NOT EXISTS (SELECT FROM public.steps s WHERE s.id=target AND s.rev=p.head
                   AND octet_length(s.frame)>0 AND encode(sha256(s.frame),'hex')=p.tip)
       THEN RETURN 'changed-path'; END IF;
    -- Text is intentional. Re-serializing jsonb would reorder the registered decks.
    desired := left(original_data,-1) || ',"cardPoolVersion":1}';
    IF desired::jsonb IS DISTINCT FROM (header || '{"cardPoolVersion":1}'::jsonb)
       OR pg_temp.replay_digest(desired)<>p.expected THEN RAISE EXCEPTION 'Unexpected pin'; END IF;
    UPDATE public.matches SET data=desired WHERE id=target AND data=original_data
      RETURNING data, summary::text AS summary INTO STRICT saved;
    IF saved.data<>desired OR pg_temp.replay_digest(saved.summary) IS DISTINCT FROM p.summary_hash
       THEN RAISE EXCEPTION 'Unexpected updated recording'; END IF;
    RETURN 'pinned';
EXCEPTION WHEN lock_not_available THEN RETURN 'busy';
END
$$;
-- Each generated statement commits independently. Sleep only outside locks.
SELECT format('INSERT INTO pg_temp.pin_results SELECT n,pg_temp.pin_catalog(n)
 FROM pg_temp.catalog_pins WHERE n BETWEEN %s AND %s ORDER BY n;', i, i+15),
 'DO $pace$ BEGIN PERFORM pg_sleep(0.04); END $pace$;'
FROM generate_series(1,(SELECT max(n) FROM pg_temp.catalog_pins),16) i
\gexec
SELECT outcome,count(*) FROM pg_temp.pin_results GROUP BY outcome ORDER BY outcome;

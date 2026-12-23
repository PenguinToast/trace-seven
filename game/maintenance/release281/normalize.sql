-- Run the reviewed file with psql. The preparation tool inserts verified
-- COPY rows at the marker. Never commit a populated file or a save.
\set ON_ERROR_STOP on
\set VERBOSITY terse
\set QUIET on
SET search_path = public, pg_temp;
SET application_name = 'trace7-normalize-281';
SET statement_timeout = '8s';
SET lock_timeout = '150ms';
CREATE TEMP TABLE candidates (
   n int GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
   game text UNIQUE NOT NULL, original text NOT NULL,
   head integer NOT NULL, revision integer NOT NULL, branch integer NOT NULL,
   epoch integer NOT NULL, pin boolean NOT NULL,
   path_digest text NOT NULL, old_digest text NOT NULL, expected text NOT NULL, replacement text,
   old_timing int NOT NULL, new_timing int NOT NULL,
   CHECK (pin OR replacement IS NOT NULL),
   CHECK (replacement IS NULL OR
          ((old_timing,new_timing) IN ((0,0),(10,11)) AND replacement LIKE '543703%'))
);
COPY pg_temp.candidates(game,original,head,revision,branch,epoch,pin,path_digest,old_digest,expected,replacement,old_timing,new_timing)
FROM STDIN WITH (DELIMITER '|', NULL '-');
-- VERIFIED_ROWS
\.

-- Do not log identifiers. Gather the unchanged match versions once, and
-- require the same tuple at the final short row lock. TS also takes this
-- lock before appending a step or changing a retained branch.
CREATE TEMP TABLE targets AS
WITH ids AS MATERIALIZED (
    SELECT c.n, m.id, c.original FROM public.matches m JOIN pg_temp.candidates c
    ON c.game=encode(sha256(convert_to(m.id,'UTF8')),'hex')
)
SELECT ids.n, m.id, m.xmin::text AS stamp, m.ctid AS location
FROM ids JOIN public.matches m ON m.id=ids.id
WHERE ids.original=encode(sha256(convert_to(m.data,'UTF8')),'hex');
CREATE UNIQUE INDEX ON pg_temp.targets(n);
CREATE TEMP TABLE results(n integer PRIMARY KEY, outcome text NOT NULL);

CREATE FUNCTION pg_temp.normalize_game(idx int) RETURNS text LANGUAGE plpgsql AS $$
DECLARE
    c pg_temp.candidates%ROWTYPE;
    target pg_temp.targets%ROWTYPE;
    original_data text;
    original_header jsonb;
    desired jsonb;
    new_data text;
    extra text := '';
    digest text;
    has_child boolean;
    pinned boolean;
    old_frame bytea;
    new_frame bytea;
    ms bigint;
BEGIN
    SELECT * INTO STRICT c FROM pg_temp.candidates WHERE n=idx;
    SELECT * INTO target FROM pg_temp.targets WHERE n=idx;
    IF NOT FOUND THEN RETURN 'changed'; END IF;
    IF NOT pg_try_advisory_xact_lock(hashtext(current_schema() || ':compact'), hashtext(target.id))
       THEN RETURN 'busy'; END IF;

    -- A rewind clears discarded frames and memory, retaining their labels.
    -- Never change the base for a readable fork or a submitted report.
    SELECT encode(sha256(convert_to(string_agg(
              s.rev::text || ':' || s.parent::text || ':' || coalesce(s.side,'') || ':' || encode(sha256(s.frame),'hex') || chr(10),
              '' ORDER BY s.rev) FILTER (WHERE octet_length(s.frame)>0),'UTF8')),'hex'),
           bool_or(s.parent=c.head AND octet_length(s.frame)>0), bool_or(s.reported)
      INTO digest, has_child, pinned FROM public.steps s WHERE s.id=target.id;
    IF digest IS DISTINCT FROM c.path_digest THEN RETURN 'changed-path'; END IF;
    IF EXISTS (SELECT FROM public.decisions d WHERE d.id=target.id AND d.rev>c.head
                  AND (d.memory IS NOT NULL OR d.memory_rev IS NOT NULL)) THEN RETURN 'retained'; END IF;
    IF c.replacement IS NOT NULL AND (has_child OR pinned) THEN
        IF NOT c.pin THEN RETURN 'retained'; END IF;
        -- The independently verified envelope pin leaves every frame intact.
        c.replacement := NULL;
    END IF;
    IF c.replacement IS NOT NULL THEN
        new_frame := decode(c.replacement,'hex');
        IF encode(sha256(new_frame),'hex') <> c.expected THEN RAISE EXCEPTION 'candidate digest'; END IF;
    END IF;
    ms := floor(extract(epoch FROM clock_timestamp())*1000)::bigint;
    SELECT m.data INTO original_data FROM public.matches m
     WHERE m.id=target.id AND m.xmin=target.stamp::xid AND m.ctid=target.location
       AND NOT (m.summary).finished AND NOT (m.summary).pruned
       AND coalesce((m.summary).guest_expires > ms,true)
       AND coalesce((m.summary).open_expires > ms,true)
       AND coalesce((m.summary).replay_expires > ms,true)
     FOR UPDATE SKIP LOCKED;
    IF NOT FOUND THEN RETURN 'changed-or-busy'; END IF;
    original_header := original_data::jsonb;
    IF original_header->>'id' IS DISTINCT FROM target.id
       OR original_header->'head' IS DISTINCT FROM to_jsonb(c.head)
       OR original_header->'revision' IS DISTINCT FROM to_jsonb(c.revision)
       OR original_header->'branch' IS DISTINCT FROM to_jsonb(c.branch)
       OR coalesce(original_header->'recordingEpoch','0'::jsonb) <> to_jsonb(c.epoch)
       OR c.epoch < 0 OR right(original_data,1) <> '}'
       OR original_header ?| ARRAY['winner','pendingTiming','nextAction','rewind','playbackOnly']
       OR (original_header ? 'cardPoolVersion') = c.pin
       THEN RETURN 'protected'; END IF;

    -- Preserve nested JSON byte-for-byte, including deck insertion order.
    desired := original_header;
    new_data := original_data;
    IF c.pin THEN
        desired := desired || '{"cardPoolVersion":1}'::jsonb;
        extra := ',"cardPoolVersion":1';
    END IF;
    IF new_frame IS NOT NULL THEN
        SELECT s.frame INTO old_frame FROM public.steps s
          WHERE s.id=target.id AND s.rev=c.head AND NOT coalesce(s.reported,false)
          FOR UPDATE SKIP LOCKED;
        IF NOT FOUND OR encode(sha256(old_frame),'hex') IS DISTINCT FROM c.old_digest THEN RETURN 'protected'; END IF;
        desired := desired || jsonb_build_object('recordingEpoch',c.epoch+1);
        IF original_header ? 'recordingEpoch' THEN
            new_data := regexp_replace(new_data, '"recordingEpoch":[0-9]+', '"recordingEpoch":'||(c.epoch+1)::text);
        ELSE
            extra := extra || ',"recordingEpoch":1';
        END IF;
    END IF;
    new_data := left(new_data,-1) || extra || '}';
    IF new_data::jsonb IS DISTINCT FROM desired THEN RETURN 'unexpected-header'; END IF;
    IF new_frame IS NOT NULL THEN
        UPDATE public.steps SET frame=new_frame
        WHERE id=target.id AND rev=c.head AND frame=old_frame;
        IF NOT FOUND THEN RAISE EXCEPTION 'step changed'; END IF;
    END IF;
    UPDATE public.matches SET data=new_data WHERE id=target.id AND data=original_data;
    IF NOT FOUND THEN RAISE EXCEPTION 'header changed'; END IF;
    IF new_frame IS NULL AND (has_child OR pinned) THEN RETURN 'pinned-only'; END IF;
    RETURN 'updated';
EXCEPTION WHEN lock_not_available THEN RETURN 'busy';
END
$$;

-- psql autocommit gives each game its own transaction. A failure rolls back
-- that game only. Existing proposals are bound to their original digest.
SELECT format('INSERT INTO pg_temp.results VALUES (%s,pg_temp.normalize_game(%s))',n,n)
FROM pg_temp.candidates ORDER BY n
\gexec
SELECT outcome, count(*) AS games, count(*) FILTER(WHERE pin) AS catalog_pins,
       count(*) FILTER(WHERE outcome='updated' AND replacement IS NOT NULL AND old_timing=0) AS explicit_timing,
       count(*) FILTER(WHERE outcome='updated' AND new_timing=11 AND old_timing=10) AS refreshed
FROM pg_temp.results JOIN pg_temp.candidates USING(n) GROUP BY outcome ORDER BY outcome;

-- Install as the game schema owner in the transaction publishing the
-- archive projection. Both releases already serialize actions by owner.
-- Keep the original data and the projected archive in agreement until the
-- last reader of matches drains. Replay grants and report pins are separate.
DO $install$
DECLARE
  ns name := current_schema();
BEGIN
  IF ns IS NULL OR ns LIKE 'pg\_%' OR ns='information_schema' THEN
    RAISE EXCEPTION 'Select the game schema for annotation synchronization';
  END IF;

  -- Bind every relation to the installation schema. Nested summary and
  -- puzzle triggers must resolve their own functions here, never in pg_temp.
  EXECUTE format($ddl$
    CREATE OR REPLACE FUNCTION %1$I.online_sync_annotations()
    RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, %1$I, pg_temp
    AS %2$L
  $ddl$, ns, format($sync$
    DECLARE
      saved record;
      doc jsonb;
      prior text;
      human text;
      seat text;
      requested text;
      at_ms numeric := extract(epoch FROM now()) * 1000;
    BEGIN
      IF TG_TABLE_SCHEMA<>%1$L OR TG_TABLE_NAME NOT IN ('matches','native_archives')
          OR TG_OP<>'UPDATE' OR TG_WHEN<>'AFTER' OR TG_LEVEL<>'ROW' OR TG_NARGS<>0
          OR OLD.id IS DISTINCT FROM NEW.id THEN
        RAISE EXCEPTION 'Invalid annotation transition';
      END IF;

      -- The two writers lock opposite halves first. A competing writer
      -- outside the ordinary owner lock must abort rather than form a
      -- cross-table deadlock. The nested callback reuses this xact lock.
      IF NOT pg_try_advisory_xact_lock(hashtextextended(
          TG_TABLE_SCHEMA || ':online-annotations:' || NEW.id, 0)) THEN
        RAISE EXCEPTION 'Concurrent annotation change' USING ERRCODE='40001';
      END IF;
      SELECT m.c,m.r,m.data AS current_data,a.metadata->>'data' AS original,
             a.claimed_name,a.abandoned
        INTO saved
        FROM %1$I.matches m JOIN %1$I.native_archives a
          ON a.kind='match' AND a.id=m.id AND a.c=m.c AND a.r=m.r
        WHERE m.id=NEW.id AND NOT EXISTS (SELECT FROM %1$I.native_matches n WHERE n.id=m.id)
        FOR UPDATE OF m,a;
      IF NOT FOUND THEN
        RAISE EXCEPTION 'Missing or shadowed recording';
      END IF;
      doc := saved.original::jsonb;
      IF doc->>'id' IS DISTINCT FROM NEW.id OR doc->>'room' IS NOT NULL
          OR saved.c='' OR saved.r='' OR (saved.c='AI')=(saved.r='AI')
          OR doc#>>'{seats,corp,owner}' IS DISTINCT FROM saved.c
          OR doc#>>'{seats,runner,owner}' IS DISTINCT FROM saved.r THEN
        RAISE EXCEPTION 'Invalid recording seats';
      END IF;
      human := CASE WHEN saved.c='AI' THEN saved.r ELSE saved.c END;
      seat := CASE WHEN saved.c='AI' THEN 'runner' ELSE 'corp' END;
      SELECT v.data INTO STRICT prior FROM %1$I.archived_matches v WHERE v.id=NEW.id;

      IF TG_TABLE_NAME='matches' THEN
        IF OLD.c IS DISTINCT FROM NEW.c OR OLD.r IS DISTINCT FROM NEW.r THEN
          RAISE EXCEPTION 'Recording seats are immutable';
        END IF;
        -- A reverse callback already sees the intended projection. Direct
        -- writes must start from it and reproduce the entire new document.
        IF NEW.data=prior THEN RETURN NULL; END IF;
        IF OLD.data IS DISTINCT FROM prior THEN
          RAISE EXCEPTION 'Recording projection changed' USING ERRCODE='40001';
        END IF;
        IF saved.claimed_name IS NULL AND doc->>'guestExpiresAt' IS NOT NULL
            AND NOT (NEW.data::jsonb ? 'guestExpiresAt') THEN
          requested := NEW.data::jsonb #>> ARRAY['seats',seat,'name'];
          UPDATE %1$I.native_archives SET claimed_name=requested
            WHERE kind='match' AND id=NEW.id AND claimed_name IS NULL AND requested IS NOT NULL;
        ELSIF NOT saved.abandoned AND NEW.data::jsonb->'heistAbandoned'='true'::jsonb THEN
          UPDATE %1$I.native_archives SET abandoned=true
            WHERE kind='match' AND id=NEW.id AND NOT abandoned;
        ELSE
          RAISE EXCEPTION 'Unsupported recording edit';
        END IF;
        IF NOT FOUND OR NOT EXISTS (
          SELECT FROM %1$I.archived_matches v WHERE v.id=NEW.id AND v.data=NEW.data
        ) THEN
          RAISE EXCEPTION 'Recording edit changed unrelated fields';
        END IF;
        RETURN NULL;
      END IF;

      -- Only one monotone action per command. The original seat identifier
      -- survives signup. Both credential paths insert the account first.
      IF OLD.kind<>'match' OR NEW.kind<>'match' OR OLD.abandoned AND NOT NEW.abandoned THEN
        RAISE EXCEPTION 'Invalid archive annotation';
      END IF;
      IF OLD.claimed_name IS DISTINCT FROM NEW.claimed_name THEN
        IF OLD.claimed_name IS NOT NULL OR NEW.claimed_name IS NULL
            OR OLD.abandoned IS DISTINCT FROM NEW.abandoned
            OR ((doc->>'guestExpiresAt')::bigint>at_ms) IS NOT TRUE
            OR (doc->>'winner' IS NULL AND doc->>'solved' IS DISTINCT FROM 'true'
                AND (doc->>'openExpiresAt')::bigint<=at_ms)
            OR NOT EXISTS (SELECT FROM %1$I.accounts u
                           WHERE u.owner=human AND u.username=NEW.claimed_name) THEN
          RAISE EXCEPTION 'Invalid guest claim';
        END IF;
      ELSIF NOT NEW.abandoned OR OLD.abandoned OR saved.c<>'AI'
          OR doc->>'heist' IS NULL OR doc->>'puzzle' IS NOT NULL
          OR (OLD.claimed_name IS NULL AND (doc->>'guestExpiresAt')::bigint<=at_ms) THEN
        RAISE EXCEPTION 'Invalid Heist abandonment';
      END IF;

      -- When the old writer initiated this edit it already supplied the
      -- exact final document. Never copy an unrelated legacy edit over it.
      IF saved.current_data=prior THEN RETURN NULL; END IF;
      IF OLD.claimed_name IS NOT NULL THEN
        doc := jsonb_set(jsonb_set(doc-'guestExpiresAt',
          ARRAY['seats',seat,'name'],to_jsonb(OLD.claimed_name)),
          ARRAY['seats',seat,'account'],'true');
      END IF;
      IF OLD.abandoned THEN
        doc := jsonb_set(doc,'{heistAbandoned}','true');
      END IF;
      UPDATE %1$I.matches SET data=prior
        WHERE id=NEW.id AND c=saved.c AND r=saved.r
          AND data=CASE WHEN OLD.claimed_name IS NULL AND NOT OLD.abandoned
                        THEN saved.original ELSE doc::text END;
      IF NOT FOUND THEN
        RAISE EXCEPTION 'Concurrent recording edit' USING ERRCODE='40001';
      END IF;
      RETURN NULL;
    END
  $sync$, ns));

  EXECUTE format('REVOKE ALL ON FUNCTION %1$I.online_sync_annotations() FROM PUBLIC',ns);
  EXECUTE format($ddl$
    CREATE OR REPLACE TRIGGER online_match_annotations
    AFTER UPDATE OF data,c,r,id ON %1$I.matches FOR EACH ROW
    WHEN (OLD.data IS DISTINCT FROM NEW.data OR OLD.c IS DISTINCT FROM NEW.c
          OR OLD.r IS DISTINCT FROM NEW.r OR OLD.id IS DISTINCT FROM NEW.id)
    EXECUTE FUNCTION %1$I.online_sync_annotations()
  $ddl$,ns);
  EXECUTE format($ddl$
    CREATE OR REPLACE TRIGGER online_archive_annotations
    AFTER UPDATE OF claimed_name,abandoned ON %1$I.native_archives FOR EACH ROW
    WHEN (OLD.claimed_name IS DISTINCT FROM NEW.claimed_name OR OLD.abandoned IS DISTINCT FROM NEW.abandoned)
    EXECUTE FUNCTION %1$I.online_sync_annotations()
  $ddl$,ns);
END
$install$;

-- Once one side has drained, remove both triggers and their owner function
-- in the same transaction as retirement or rollback, without CASCADE.

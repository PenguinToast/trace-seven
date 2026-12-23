
  DO $install$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_attribute
                   WHERE attrelid='matches'::regclass AND attname='summary' AND NOT attisdropped) THEN
      LOCK TABLE matches IN ACCESS EXCLUSIVE MODE NOWAIT;
      ALTER TABLE matches ADD COLUMN summary match_summary;
      CREATE TRIGGER record_match_summary BEFORE INSERT OR UPDATE ON matches
        FOR EACH ROW EXECUTE FUNCTION record_match_summary();
    END IF;
  END $install$;

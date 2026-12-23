
  CREATE TABLE IF NOT EXISTS puzzle_stats (
    puzzle text NOT NULL,
    player bytea NOT NULL,
    solved boolean NOT NULL,
    rewinds bigint NOT NULL,
    restarts bigint NOT NULL,
    PRIMARY KEY (puzzle, player)
  );

  CREATE OR REPLACE FUNCTION puzzle_contribution(m matches) RETURNS SETOF puzzle_stats
  LANGUAGE sql STABLE ROWS 1 AS $$
    SELECT m.puzzle_id,
           sha256(convert_to(m.puzzle_id || ':' || CASE WHEN m.c = 'AI' THEN m.r ELSE m.c END, 'UTF8')),
           coalesce(g.solved, false), coalesce(g."puzzleRewinds", 0), coalesce(g."puzzleRestarts", 0)
    FROM json_to_record(m.data::json) AS g(revision int, solved boolean, "puzzleRewinds" bigint, "puzzleRestarts" bigint)
    WHERE g.revision > 0 OR g.solved
  $$;

  CREATE OR REPLACE FUNCTION record_puzzle_stats() RETURNS trigger LANGUAGE plpgsql AS $$
  DECLARE
    played puzzle_stats;
    prior puzzle_stats;
  BEGIN
    SELECT * INTO played FROM puzzle_contribution(NEW);
    IF NOT FOUND THEN RETURN NULL; END IF;
    IF TG_OP = 'UPDATE' THEN
      SELECT * INTO prior FROM puzzle_contribution(OLD);
      IF played IS NOT DISTINCT FROM prior THEN RETURN NULL; END IF;
    END IF;
    INSERT INTO puzzle_stats VALUES (
      played.puzzle, played.player, played.solved,
      greatest(0, played.rewinds - coalesce(prior.rewinds, 0)),
      greatest(0, played.restarts - coalesce(prior.restarts, 0))
    ) ON CONFLICT (puzzle, player) DO UPDATE SET
      solved = puzzle_stats.solved OR excluded.solved,
      rewinds = puzzle_stats.rewinds + excluded.rewinds,
      restarts = puzzle_stats.restarts + excluded.restarts;
    RETURN NULL;
  END
  $$;

  -- Installing the trigger holds off concurrent writers until the backfill
  -- commits. It also covers older replicas during a rolling upgrade.
  CREATE OR REPLACE TRIGGER puzzle_stats_on_save AFTER INSERT OR UPDATE ON matches
    FOR EACH ROW WHEN (NEW.puzzle_id IS NOT NULL) EXECUTE FUNCTION record_puzzle_stats();
  INSERT INTO puzzle_stats
    SELECT s.puzzle, s.player, bool_or(s.solved), sum(s.rewinds), sum(s.restarts)
    FROM matches m CROSS JOIN LATERAL puzzle_contribution(m) s
    WHERE m.puzzle_id IS NOT NULL
    GROUP BY s.puzzle, s.player
    ON CONFLICT (puzzle, player) DO NOTHING;

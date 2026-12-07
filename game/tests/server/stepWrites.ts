import type { Client } from 'pg'

// Use the disposable test schema so the trigger also sees writes from other
// connections. Count every row written, even if it is replaced before COMMIT.
export async function trackStepWrites(db: Client) {
  await db.query(`
    CREATE TABLE step_writes (id text, rev int, op text, bytes int);
    CREATE FUNCTION track_step_write() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
      INSERT INTO step_writes VALUES (
        coalesce(NEW.id, OLD.id), coalesce(NEW.rev, OLD.rev), TG_OP,
        coalesce(octet_length(NEW.frame), 0) + coalesce(octet_length(NEW.key), 0)
      );
      RETURN NULL;
    END; $$;
    CREATE TRIGGER track_write AFTER INSERT OR UPDATE OR DELETE ON steps
      FOR EACH ROW EXECUTE FUNCTION track_step_write()
  `)
}

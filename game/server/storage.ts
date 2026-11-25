import pg from 'pg'

// Keep serialized game data as text. Reordering a deck's keys (e.g., in
// jsonb) can change a seeded deal and make an existing save unreplayable.
const schema = `
  CREATE TABLE IF NOT EXISTS rooms(id text PRIMARY KEY, data text NOT NULL);
  CREATE TABLE IF NOT EXISTS matches(id text PRIMARY KEY, c text NOT NULL, r text NOT NULL, data text NOT NULL);
  CREATE INDEX IF NOT EXISTS matches_c ON matches(c);
  CREATE INDEX IF NOT EXISTS matches_r ON matches(r);
  CREATE TABLE IF NOT EXISTS steps(
    id text, rev integer, parent integer NOT NULL, side text, key text, frame bytea NOT NULL,
    PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS decisions(
    id text, rev integer, turn integer, phase text, label text, memory text, PRIMARY KEY(id,rev)
  );
  CREATE TABLE IF NOT EXISTS receipts(
    owner text, id text, hash text NOT NULL, result text NOT NULL, PRIMARY KEY(owner,id)
  );
`

// Live engines and AI timers belong to one process. Hold the writer lock
// on the connection doing all game writes, including imports. Never pool
// or reconnect this client: loss of the session also loses the lock.
export async function openStorage(connectionString = process.env.DATABASE_URL) {
  if (!connectionString) throw Error('Set DATABASE_URL to a PostgreSQL connection URL')
  const db = new pg.Client({ connectionString })
  await db.connect()
  try {
    const { rows } = await db.query(
      "SELECT pg_try_advisory_lock(hashtext('netrunner'),hashtext(current_schema())) AS acquired",
    )
    if (!rows[0].acquired) throw Error('Another Netrunner writer holds the PostgreSQL lock')
    await db.query(schema)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

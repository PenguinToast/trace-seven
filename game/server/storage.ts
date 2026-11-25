import pg from 'pg'
import { gameSchema } from './schema.ts'
import { publicOrigin } from './network.ts'
import { verifyRuntimeSchema } from './initialize.ts'

// Imports, offline migrations and older runtimes take the exclusive schema
// lock. Active game replicas hold it in shared mode on their game connection.
// Loss of that session requires a restart and fresh in-memory state.
async function connect(connectionString = process.env.DATABASE_URL) {
  if (!connectionString) throw Error('Set DATABASE_URL to a PostgreSQL connection URL')
  const db = new pg.Client({ connectionString })
  await db.connect()
  try {
    let initialized = false
    if (publicOrigin) {
      // Check the login role and roles it could assume before serving clients.
      const { rows } = await db.query(`
        SELECT EXISTS (
          SELECT 1 FROM pg_roles WHERE pg_has_role(session_user, oid, 'MEMBER')
            AND (rolsuper OR rolcreaterole OR rolcreatedb OR rolbypassrls OR rolreplication
                 OR rolname IN ('pg_execute_server_program','pg_read_server_files','pg_write_server_files',
                                'pg_read_all_data','pg_write_all_data','pg_signal_backend'))
        ) AS privileged,
        (SELECT bool_and(to_regclass(t) IS NOT NULL)
           FROM unnest(ARRAY['rooms','matches','steps','decisions','receipts']) AS t) AS initialized`)
      if (rows[0].privileged) throw Error('Use a dedicated unprivileged PostgreSQL role for public hosting.')
      initialized = rows[0].initialized
      await db.query("SET statement_timeout = '15s'; SET lock_timeout = '5s'")
    }
    return { db, initialized }
  } catch (error) {
    await db.end()
    throw error
  }
}

export async function acquireWriter(db: pg.Client): Promise<boolean> {
  const { rows } = await db.query("SELECT pg_try_advisory_lock(hashtext('netrunner'),hashtext(current_schema())) AS acquired")
  return rows[0].acquired
}

export async function openStandby() {
  if (!publicOrigin) throw Error('A replicated game requires PUBLIC_ORIGIN')
  const { db } = await connect()
  try {
    await verifyRuntimeSchema(db)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

export async function joinReplicas(db: pg.Client, replacingExclusive = false) {
  const key = "hashtext('netrunner'), hashtext(current_schema())"
  const { rows } = await db.query('SELECT pg_try_advisory_lock_shared(' + key + ') AS acquired')
  if (!rows[0].acquired) throw Error('An exclusive Netrunner writer or migration is still active')
  // The socket bridge first takes the old exclusive lock. Downgrade it
  // without any unlocked interval so a legacy process cannot slip in.
  if (replacingExclusive) await db.query('SELECT pg_advisory_unlock(' + key + ')')
  await verifyRuntimeSchema(db)
}

export async function openStorage(connectionString = process.env.DATABASE_URL) {
  const { db, initialized } = await connect(connectionString)
  try {
    if (!(await acquireWriter(db))) throw Error('Another Netrunner writer holds the PostgreSQL lock')
    if (!initialized) await db.query(gameSchema)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

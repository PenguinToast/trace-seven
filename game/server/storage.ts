import pg from 'pg'
import { gameSchema } from './schema.ts'
import { publicOrigin } from './network.ts'

// Live engines and AI timers belong to one process. Hold the writer lock
// on the connection doing all game writes, including imports. Never pool
// or reconnect this client: loss of the session also loses the lock.
export async function openStorage(connectionString = process.env.DATABASE_URL) {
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
    const { rows } = await db.query(
      "SELECT pg_try_advisory_lock(hashtext('netrunner'),hashtext(current_schema())) AS acquired",
    )
    if (!rows[0].acquired) throw Error('Another Netrunner writer holds the PostgreSQL lock')
    if (!initialized) await db.query(gameSchema)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

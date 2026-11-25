import pg from 'pg'
import { accountSchema, gameSchema } from './schema.ts'

const connectionString = process.env.DATABASE_URL
const runtimeRole = process.env.GAME_RUNTIME_ROLE
if (!connectionString || !runtimeRole) throw Error('Set DATABASE_URL and GAME_RUNTIME_ROLE for schema initialization.')

const db = new pg.Client({ connectionString })
await db.connect()
try {
  await db.query('BEGIN')
  await db.query('SET LOCAL search_path = public')
  const { rows } = await db.query(
    `SELECT pg_try_advisory_xact_lock(hashtext('netrunner'), hashtext(current_schema())) AS acquired,
            quote_ident(current_database()) AS database, quote_ident(rolname) AS role
       FROM pg_roles WHERE rolname = $1 AND rolcanlogin`,
    [runtimeRole],
  )
  if (!rows.length) throw Error('Create the game runtime login before initializing the database.')
  if (!rows[0].acquired) throw Error('Stop the active Netrunner writer before initializing its schema.')

  await db.query(gameSchema)
  await db.query(accountSchema)
  const { database, role } = rows[0]
  await db.query(`GRANT CONNECT ON DATABASE ${database} TO ${role}`)
  await db.query(`GRANT USAGE ON SCHEMA public TO ${role}`)
  await db.query(`GRANT SELECT, INSERT, UPDATE, DELETE ON
    rooms, matches, steps, decisions, receipts, accounts, sessions TO ${role}`)
  await db.query('COMMIT')
  console.log('Netrunner schema and runtime grants ready.')
} finally {
  // Closing the connection also rolls back a failed initialization.
  await db.end()
}

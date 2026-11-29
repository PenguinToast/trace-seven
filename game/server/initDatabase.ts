import pg from 'pg'
import { publishBundles } from './bundles.ts'
import { initializeDatabase } from './initialize.ts'

const connectionString = process.env.DATABASE_URL
const runtimeRole = process.env.GAME_RUNTIME_ROLE
if (!connectionString || !runtimeRole) throw Error('Set DATABASE_URL and GAME_RUNTIME_ROLE for schema initialization.')

const db = new pg.Client({ connectionString })
await db.connect()
try {
  await db.query('SET search_path = public')
  await initializeDatabase(db, runtimeRole, { dedicatedRole: true })
  await publishBundles(db)
  console.log('Netrunner schema, runtime grants and browser assets ready.')
} finally {
  await db.end()
}

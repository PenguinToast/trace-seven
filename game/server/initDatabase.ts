import { connectPrimary } from './primary.ts'
import { initializeDatabase } from './initialize.ts'

const connectionString = process.env.DATABASE_URL
const runtimeRole = process.env.GAME_RUNTIME_ROLE
if (!connectionString || !runtimeRole) throw Error('Set DATABASE_URL and GAME_RUNTIME_ROLE for schema initialization.')

const db = await connectPrimary(connectionString)
try {
  await db.query('SET search_path = public')
  await initializeDatabase(db, runtimeRole, { dedicatedRole: true })
  console.log('Netrunner schema and runtime grants ready.')
} finally {
  await db.end()
}

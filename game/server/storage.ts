import type pg from 'pg'
import { connectPrimary } from './primary.ts'
import { accountSchema, bugReportMailSchema, bugReportSchema, lobbyChatSchema, originalGameSchema, playerCardSchema, playerRewardsSchema, puzzleAuthorSchema, puzzleCatalogSchema, puzzleSocialSchema, puzzleStatsSchema, reportPathSchema, startGuardSchema, standaloneSigningSchema, storageUpgradeSchema } from './schema.ts'
import { upgradeMatchSummaries } from './upgradeMatchSummaries.ts'
import { publicOrigin } from './network.ts'
import { seedHeistRewards } from './rewards.ts'
import { seedPuzzles, verifyMatchStorage, verifyRuntimeSchema } from './initialize.ts'

// A standalone game takes the exclusive schema lock. Active game replicas
// hold it in shared mode on their game connection.
// Loss of that session requires a restart and fresh in-memory state.
async function connect(role: 'game' | 'worker', connectionString = process.env.DATABASE_URL) {
  const db = await connectPrimary(connectionString, role === 'worker' ? 5000 : undefined, role === 'game')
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

const schemaLock = "hashtext('netrunner'), hashtext(current_schema())"

// Like the archive session, this short-lived connection is covered by the
// game process's schema lock. It needs to write verified playback frames.
export async function openCompaction() {
  const { db } = await connect('worker')
  try {
    await db.query("SET application_name = 'trace7-compaction'; SET lock_timeout = '100ms'; SET idle_in_transaction_session_timeout = '15s'")
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

// The gameplay connection already holds the schema lock for this process.
export async function openArchive() {
  // Check revocations against the primary before making the session
  // read-only. Leave time for the archive worker's own startup deadline.
  const { db } = await connect('worker')
  try {
    await db.query("SET default_transaction_read_only = on; SET application_name = 'trace7-archive'")
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

export async function openReplica() {
  if (!publicOrigin) throw Error('A replicated game requires PUBLIC_ORIGIN')
  const { db } = await connect('game')
  try {
    const { rows } = await db.query('SELECT pg_try_advisory_lock_shared(' + schemaLock + ') AS acquired')
    if (!rows[0].acquired) throw Error('An exclusive Netrunner writer or migration is still active')
    await verifyRuntimeSchema(db)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

export async function openStorage(connectionString = process.env.DATABASE_URL) {
  const { db, initialized } = await connect('game', connectionString)
  try {
    const { rows } = await db.query('SELECT pg_try_advisory_lock(' + schemaLock + ') AS acquired')
    if (!rows[0].acquired) throw Error('Another Netrunner writer holds the PostgreSQL lock')
    if (!initialized) await db.query(originalGameSchema)
    if (!(await db.query("SELECT to_regclass('receipts_recent') AS ready")).rows[0].ready)
      await db.query(storageUpgradeSchema)
    if (!(await db.query(
      "SELECT 1 FROM pg_attribute WHERE attrelid='steps'::regclass AND attname='reported' AND NOT attisdropped",
    )).rowCount) await db.query(reportPathSchema)
    if (!(await db.query("SELECT to_regclass('puzzle_catalog') AS ready")).rows[0].ready) {
      if (initialized) throw Error('Run server/initDatabase.ts as the database owner to install puzzle_catalog.')
      await db.query('BEGIN')
      await db.query(puzzleCatalogSchema)
      await seedPuzzles(db)
      await db.query('COMMIT')
    } else {
      // The public runtime only reads the migration owner's catalog.
      await db.query('SELECT id FROM puzzle_catalog LIMIT 0')
    }
    if (!(await db.query("SELECT to_regclass('player_rewards') AS ready")).rows[0].ready) {
      if (initialized) throw Error('Run server/initDatabase.ts as the database owner to install player_rewards.')
      await db.query('BEGIN')
      await db.query(playerRewardsSchema)
      await seedHeistRewards(db)
      await db.query('COMMIT')
    }
    for (const [table, sql] of [['bug_reports', bugReportSchema], ['bug_report_mail', bugReportMailSchema], ['lobby_messages', lobbyChatSchema],
      ['choice_signing', standaloneSigningSchema], ['accounts', accountSchema], ['puzzle_drafts', puzzleAuthorSchema], ['puzzle_comments', puzzleSocialSchema],
      ['puzzle_stats', puzzleStatsSchema], ['player_cards', playerCardSchema], ['game_start_guards', startGuardSchema]]) {
      if ((await db.query('SELECT to_regclass($1) AS ready', [table])).rows[0].ready) continue
      try {
        await db.query(sql)
      } catch (error) {
        if ((error as pg.DatabaseError).code === '42501')
          throw Error('Run server/initDatabase.ts as the database owner to install ' + table + '.')
        throw error
      }
    }
    if (!initialized) await upgradeMatchSummaries(db)
    await verifyMatchStorage(db)
    return db
  } catch (error) {
    await db.end()
    throw error
  }
}

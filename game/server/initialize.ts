import { createHash, randomBytes } from 'node:crypto'
import type pg from 'pg'
import { checkRuntimeRole } from './runtimeRole.ts'
import { summaryColumn, upgradeMatchSummaries } from './upgradeMatchSummaries.ts'
import {
  accountSchema, adminSchema, attemptSchema, bugReportMailSchema, bugReportSchema, choiceSigningSchema, emailSchema, joinPushSchema, legacyBundleSchema, lobbyChatSchema, matchSummarySchema, originalGameSchema,
  playerCardSchema, playerRewardsSchema, puzzleAuthorSchema, puzzleCatalogSchema, puzzleSocialSchema, puzzleStatsSchema, releaseChangesSchema, releaseHistorySchema, releaseSchema, replaySharingSchema, reportPathSchema, roomDefaultsSchema, sessionSignInSchema, startGuardSchema, storageUpgradeSchema, timingDefaultsSchema,
} from './schema.ts'
import { seedHeistRewards } from './rewards.ts'
import { authClusterSchema } from './authClusterSchema.ts'

// The transition from the built-in library to a database happens once,
// in the same transaction as the table and migration ledger entry.
export async function seedPuzzles(db: pg.Client) {
  const { puzzles } = await import('../puzzles/index.ts')
  await db.query(`
    INSERT INTO puzzle_catalog (id, definition)
    SELECT value->>'id', value FROM jsonb_array_elements($1::jsonb) WITH ORDINALITY ORDER BY ordinality
    ON CONFLICT (id) DO NOTHING`, [JSON.stringify(puzzles)])
}

// Frozen migration history for the TypeScript comparison fixtures.
// Managed games are initialized by the Rust trace7-init executable.
type Migration = { sql: string; minimumRuntime: number; online?: true; seed?: (db: pg.Client) => Promise<void> }
const migrations: Migration[] = [
  { sql: originalGameSchema + accountSchema, minimumRuntime: 1 },
  { sql: authClusterSchema + legacyBundleSchema, minimumRuntime: 1, online: true },
  { sql: releaseSchema, minimumRuntime: 1, online: true },
  { sql: emailSchema, minimumRuntime: 1, online: true },
  { sql: bugReportSchema, minimumRuntime: 1, online: true },
  { sql: releaseHistorySchema, minimumRuntime: 1, online: true },
  { sql: storageUpgradeSchema + attemptSchema, minimumRuntime: 1, online: true },
  { sql: lobbyChatSchema, minimumRuntime: 1, online: true },
  { sql: replaySharingSchema, minimumRuntime: 1, online: true },
  { sql: reportPathSchema + adminSchema, minimumRuntime: 1, online: true },
  { sql: releaseChangesSchema, minimumRuntime: 1, online: true },
  { sql: puzzleCatalogSchema, seed: seedPuzzles, minimumRuntime: 1, online: true },
  { sql: bugReportMailSchema, minimumRuntime: 1, online: true },
  { sql: puzzleAuthorSchema, minimumRuntime: 1, online: true },
  { sql: timingDefaultsSchema, minimumRuntime: 1, online: true },
  { sql: sessionSignInSchema, minimumRuntime: 1, online: true },
  { sql: puzzleSocialSchema, minimumRuntime: 1, online: true },
  { sql: puzzleStatsSchema, minimumRuntime: 1, online: true },
  { sql: playerCardSchema, minimumRuntime: 1, online: true },
  { sql: roomDefaultsSchema, minimumRuntime: 1, online: true },
  { sql: joinPushSchema, minimumRuntime: 1, online: true },
  { sql: startGuardSchema, minimumRuntime: 1, online: true },
  { sql: playerRewardsSchema, seed: seedHeistRewards, minimumRuntime: 1, online: true },
  { sql: choiceSigningSchema, minimumRuntime: 1, online: true, seed: async db => {
    await db.query('INSERT INTO choice_signing(id,secret) VALUES (true,$1) ON CONFLICT DO NOTHING', [randomBytes(32)])
  } },
  { sql: matchSummarySchema, minimumRuntime: 1, online: true },
]
const checksums = migrations.map(migration => createHash('sha256').update(migration.sql).digest('hex'))
const tables = ['puzzle_drafts', 'rooms', 'matches', 'steps', 'decisions', 'receipts', 'accounts', 'sessions', 'account_attempts', 'email_verifications', 'join_push_devices', 'join_push_deliveries']
const permissions = ['SELECT', 'INSERT', 'UPDATE', 'DELETE']
type Revision = { version: number; minimum_runtime: number; checksum: string }

// Check after acquiring the schema lease and before any DDL. A standalone
// Rust game has no migration ledger and may have retired all the old tables.
export async function referenceHistory(db: pg.Client): Promise<Revision[]> {
  const { rows: [schema] } = await db.query(`
    SELECT to_regclass('netrunner_migrations') IS NOT NULL AS managed,
           EXISTS (SELECT 1 FROM unnest(ARRAY['native_matches','native_steps','native_rooms',
             'native_bootstrap','native_archives','archived_matches']) AS t WHERE to_regclass(t) IS NOT NULL) AS native`)
  if (schema.native)
    throw Error('The TypeScript reference cannot use Rust game storage. Run comparisons in a separate disposable schema.')
  if (!schema.managed) return []
  const { rows } = await db.query<Revision>(
    'SELECT version, minimum_runtime, checksum FROM netrunner_migrations ORDER BY version',
  )
  for (const [i, row] of rows.entries()) {
    const migration = migrations[i]
    if (row.version !== i + 1 || row.minimum_runtime < (rows[i - 1]?.minimum_runtime ?? 1))
      throw Error('Invalid Netrunner schema migration history.')
    if (migration && (row.checksum !== checksums[i] || row.minimum_runtime !== migration.minimumRuntime))
      throw Error('Installed Netrunner migration differs from this release. Append a new migration instead.')
  }
  if ((rows.at(-1)?.minimum_runtime ?? 1) > migrations.length)
    throw Error('The installed Netrunner schema requires a newer game release.')
  return rows
}

async function runtimeGrants(db: pg.Client, role: string) {
  const { rows } = await db.query(`
    SELECT has_database_privilege($1::name, current_database(), 'CONNECT')
       AND has_schema_privilege($1::name, current_schema(), 'USAGE')
       AND has_table_privilege($1::name, 'netrunner_migrations', 'SELECT')
       AND has_table_privilege($1::name, 'player_rewards', 'SELECT')
       AND has_table_privilege($1::name, 'player_rewards', 'INSERT')
       AND has_table_privilege($1::name, 'choice_signing', 'SELECT')
       AND has_table_privilege($1::name, 'join_push_keys', 'SELECT')
       AND has_table_privilege($1::name, 'join_push_keys', 'INSERT')
       AND has_table_privilege($1::name, 'puzzle_catalog', 'SELECT')
       AND has_table_privilege($1::name, 'player_cards', 'SELECT')
       AND has_table_privilege($1::name, 'player_cards', 'INSERT')
       AND has_column_privilege($1::name, 'player_cards', 'privacy', 'UPDATE')
       AND has_column_privilege($1::name, 'player_cards', 'revision', 'UPDATE')
       AND has_column_privilege($1::name, 'player_cards', 'link_key', 'UPDATE')
       AND has_table_privilege($1::name, 'puzzle_stats', 'SELECT')
       AND has_table_privilege($1::name, 'puzzle_stats', 'INSERT')
       AND has_column_privilege($1::name, 'puzzle_stats', 'solved', 'UPDATE')
       AND has_column_privilege($1::name, 'puzzle_stats', 'rewinds', 'UPDATE')
       AND has_column_privilege($1::name, 'puzzle_stats', 'restarts', 'UPDATE')
       AND has_function_privilege($1::name, 'puzzle_contribution(matches)', 'EXECUTE')
       AND has_function_privilege($1::name, 'record_puzzle_stats()', 'EXECUTE')
       AND has_function_privilege($1::name, 'match_summary_for(text,text,text,text)', 'EXECUTE')
       AND has_table_privilege($1::name, 'puzzle_comments', 'SELECT')
       AND has_table_privilege($1::name, 'puzzle_comments', 'INSERT')
       AND has_table_privilege($1::name, 'puzzle_comments', 'DELETE')
       AND has_table_privilege($1::name, 'puzzle_snapshots', 'SELECT')
       AND has_table_privilege($1::name, 'puzzle_snapshots', 'INSERT')
       AND has_table_privilege($1::name, 'puzzle_snapshots', 'DELETE')
       AND has_table_privilege($1::name, 'game_releases', 'SELECT')
       AND has_table_privilege($1::name, 'game_releases', 'INSERT')
       AND has_table_privilege($1::name, 'game_release_changes', 'SELECT')
       AND has_table_privilege($1::name, 'game_release_changes', 'INSERT')
       AND has_table_privilege($1::name, 'bug_reports', 'INSERT')
       AND has_column_privilege($1::name, 'bug_reports', 'reporter', 'SELECT')
       AND has_column_privilege($1::name, 'bug_reports', 'created_at', 'SELECT')
       AND has_table_privilege($1::name, 'bug_report_mail', 'SELECT')
       AND has_table_privilege($1::name, 'bug_report_mail', 'INSERT')
       AND has_table_privilege($1::name, 'bug_report_mail', 'DELETE')
       AND has_column_privilege($1::name, 'bug_report_mail', 'attempts', 'UPDATE')
       AND has_column_privilege($1::name, 'bug_report_mail', 'uncertain_since', 'UPDATE')
       AND has_column_privilege($1::name, 'bug_report_mail', 'next_attempt', 'UPDATE')
       AND has_table_privilege($1::name, 'admin_reports', 'SELECT')
       AND has_column_privilege($1::name, 'admin_reports', 'resolved_at', 'UPDATE')
       AND has_table_privilege($1::name, 'admin_accounts', 'SELECT')
       AND has_table_privilege($1::name, 'lobby_messages', 'SELECT')
       AND has_table_privilege($1::name, 'lobby_messages', 'INSERT')
       AND has_table_privilege($1::name, 'lobby_messages', 'DELETE')
       AND has_table_privilege($1::name, 'game_start_guards', 'SELECT')
       AND has_table_privilege($1::name, 'game_start_guards', 'INSERT')
       AND has_table_privilege($1::name, 'game_start_guards', 'DELETE')
       AND NOT EXISTS (
         SELECT 1 FROM unnest($2::text[]) t CROSS JOIN unnest($3::text[]) p
          WHERE NOT coalesce(has_table_privilege($1::name, to_regclass(t), p), false)
       ) AS ready`, [role, tables, permissions])
  return rows[0].ready === true
}

// A restored ledger can outlive its signing row or summary trigger. Check
// with the serving login before advertising readiness or recording a release.
export async function verifyMatchStorage(db: pg.Client) {
  if (!(await db.query('SELECT 1 FROM choice_signing WHERE id AND octet_length(secret)=32')).rowCount)
    throw Error('Restore the live choice signing key before starting the game.')
  if (!await summaryColumn(db) || (await db.query('SELECT 1 FROM matches WHERE summary IS NOT DISTINCT FROM NULL LIMIT 1')).rowCount)
    throw Error('Install and backfill match summaries before starting the game.')
}

// Run under the serving replica's maintenance lock with its own credentials.
export async function verifyRuntimeSchema(db: pg.Client) {
  if ((await referenceHistory(db)).length < migrations.length)
    throw Error('Initialize a disposable TypeScript reference schema before starting the comparison replica.')
  const { rows } = await db.query('SELECT current_user AS role')
  if (!await runtimeGrants(db, rows[0].role))
    throw Error('Netrunner runtime database grants are incomplete.')
  await verifyMatchStorage(db)
}

export async function initializeDatabase(db: pg.Client, runtimeRole: string, { dedicatedRole = false } = {}) {
  // Serialize initializers across batch commits without taking the game
  // replicas' lease. Always release this session lock, even on a timeout.
  const lock = "hashtext('netrunner-schema'), hashtext(current_schema())"
  let locked = false
  await db.query('BEGIN')
  try {
    await db.query("SET LOCAL lock_timeout = '5s'")
    await db.query(`SELECT pg_advisory_lock(${lock})`)
    locked = true
    const { rows } = await db.query(`
      SELECT quote_ident(current_database()) AS database, quote_ident(current_schema()) AS schema,
             quote_ident(rolname) AS role FROM pg_roles WHERE rolname = $1 AND rolcanlogin`, [runtimeRole])
    if (!rows.length) throw Error('Create the game runtime login before initializing the database.')
    if (dedicatedRole) await checkRuntimeRole(db, runtimeRole)

    const revisions = await referenceHistory(db)
    let previousMinimum = revisions.at(-1)?.minimum_runtime ?? 0
    for (let i = revisions.length; i < migrations.length; i++) {
      const version = i + 1
      const migration = migrations[i]
      if (migration.minimumRuntime < Math.max(1, previousMinimum) || migration.minimumRuntime > version)
        throw Error('Invalid minimum compatible runtime for Netrunner migration ' + version)
      if (migration.online && migration.minimumRuntime > previousMinimum)
        throw Error('An online Netrunner migration cannot drop compatibility with a live writer.')
      if (!migration.online) {
        const result = await db.query("SELECT pg_try_advisory_xact_lock(hashtext('netrunner'), hashtext(current_schema())) AS acquired")
        if (!result.rows[0].acquired) throw Error('Stop the active Netrunner writer before applying migration ' + version)
      }
      if (version === 1) await db.query(`CREATE TABLE netrunner_migrations (
        version integer PRIMARY KEY CHECK (version > 0),
        minimum_runtime integer NOT NULL CHECK (minimum_runtime BETWEEN 1 AND version),
        checksum text NOT NULL
      )`)
      if (version === 25) {
        // Older writers continue serving. A new replica requires the
        // ledger entry below, published only after the last batch commits.
        await db.query('COMMIT')
        await upgradeMatchSummaries(db, runtimeRole)
        await db.query("BEGIN; SET LOCAL lock_timeout = '5s'")
      } else {
        await db.query(migration.sql)
      }
      await migration.seed?.(db)
      await db.query('INSERT INTO netrunner_migrations(version, minimum_runtime, checksum) VALUES ($1, $2, $3)',
        [version, migration.minimumRuntime, checksums[i]])
      previousMinimum = migration.minimumRuntime
    }
    if (!await runtimeGrants(db, runtimeRole)) {
      const { database, schema, role } = rows[0]
      await db.query(`GRANT CONNECT ON DATABASE ${database} TO ${role}`)
      await db.query(`GRANT USAGE ON SCHEMA ${schema} TO ${role}`)
      await db.query(`GRANT SELECT, INSERT ON game_releases, game_release_changes TO ${role}`)
      await db.query(`GRANT INSERT, SELECT(reporter,created_at) ON bug_reports TO ${role}`)
      await db.query(`GRANT SELECT, INSERT, DELETE, UPDATE(attempts,next_attempt,uncertain_since) ON bug_report_mail TO ${role}`)
      await db.query(`GRANT SELECT, UPDATE(resolved_at) ON admin_reports TO ${role}`)
      await db.query(`GRANT SELECT ON admin_accounts TO ${role}`)
      await db.query(`GRANT SELECT ON netrunner_migrations, puzzle_catalog, choice_signing TO ${role}`)
      await db.query(`GRANT SELECT, INSERT ON join_push_keys, player_rewards TO ${role}`)
      await db.query(`GRANT SELECT, INSERT, UPDATE(privacy,revision,link_key) ON player_cards TO ${role}`)
      await db.query(`GRANT SELECT, INSERT, UPDATE(solved,rewinds,restarts) ON puzzle_stats TO ${role}`)
      await db.query(`GRANT EXECUTE ON FUNCTION puzzle_contribution(matches), record_puzzle_stats() TO ${role}`)
      await db.query(`GRANT EXECUTE ON FUNCTION match_summary_for(text,text,text,text) TO ${role}`)
      await db.query(`GRANT SELECT, INSERT, DELETE ON lobby_messages, puzzle_snapshots, puzzle_comments, game_start_guards TO ${role}`)
      await db.query(`GRANT ${permissions.join(', ')} ON ${tables.join(', ')} TO ${role}`)
      if (!await runtimeGrants(db, runtimeRole)) throw Error('Could not prepare Netrunner runtime grants.')
    }
    // Default privileges can grant unwanted access to newly created tables.
    if (dedicatedRole && revisions.length < migrations.length) await checkRuntimeRole(db, runtimeRole)
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  } finally {
    if (locked) await db.query(`SELECT pg_advisory_unlock(${lock})`)
  }
}

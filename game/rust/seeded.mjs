// Test-only deterministic deals. The release server chooses its own seeds.
// Pass synthetic registrations through a one-use table in the isolated test
// schema so neither the CLI nor a log ever contains a deck or credential.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'

let harness
export function prepareOpenings() {
  if (harness) return
  const env = { ...process.env }
  if (env.CARGO_TARGET_DIR) env.CARGO_TARGET_DIR = resolve(env.CARGO_TARGET_DIR)
  const log = execFileSync('cargo', ['test', '--locked', '--config', 'profile.test.debug=0',
    '-p', 'trace7-server', '--bin', 'trace7-server', '--no-run', '--message-format=json-render-diagnostics'], {
    cwd: fileURLToPath(new URL('.', import.meta.url)), env, encoding: 'utf8',
    maxBuffer: 16 * 1024 ** 2, stdio: ['ignore', 'pipe', 'inherit'],
  })
  const files = log.trim().split('\n').map(line => JSON.parse(line)).filter(record =>
    record.reason === 'compiler-artifact' && record.target.name === 'trace7-server' && record.profile.test)
  assert.equal(files.length, 1)
  harness = files[0].executable
  assert.ok(harness)
}

export async function openings({ db, url, owner }, games) {
  prepareOpenings()
  const token = randomUUID()
  const { rows: [guard] } = await db.query(`SELECT inet_server_addr() IS NULL AND (
    current_schema() ~ '^nr_test_[a-f0-9]{32}$' OR
    (current_database()='bench' AND current_user='bench_owner' AND current_schema()='public'))
    AND NOT EXISTS (SELECT FROM native_matches) AS disposable`)
  assert.equal(guard.disposable, true)
  await db.query('CREATE TABLE test_openings (token text, ordinal integer PRIMARY KEY, body jsonb, id text)')
  try {
    await db.query(`INSERT INTO test_openings(token, ordinal, body)
      SELECT $1, n, game FROM jsonb_array_elements($2) WITH ORDINALITY AS deals(game, n)`,
      [token, JSON.stringify(games)])
    execFileSync(harness, ['--ignored', '--exact', 'native::rooms::tests::seeded::openings'], {
      env: { DATABASE_URL: owner ?? url, TRACE7_TEST_OPENINGS: token },
      timeout: 60_000, stdio: ['ignore', 'pipe', 'inherit'],
    })
    const { rows } = await db.query(`SELECT o.id FROM test_openings o
      JOIN native_matches USING(id) JOIN native_steps s USING(id)
      WHERE token=$1 AND s.rev=0 ORDER BY o.ordinal`, [token])
    assert.equal(rows.length, games.length)
    return rows.map(row => row.id)
  } finally {
    await db.query('DROP TABLE test_openings')
  }
}

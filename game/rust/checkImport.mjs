// Generate synthetic TypeScript saves in an isolated PostgreSQL schema, stop
// the server, and exercise both offline commands and live continuation.
// From game/ run ./postgres run node --experimental-strip-types rust/checkImport.mjs
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { decks } from '../catalog.ts'
import { matchStore } from '../server/matchStore.ts'
import { saveTiming } from '../server/accounts/timing.ts'
import { localServer, peerSeat, session, testDB } from '../tests/server/testServer.ts'

const game = fileURLToPath(new URL('../', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' +
  Buffer.from(game + '.postgres').toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local)
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
const binary = resolve(game, 'rust/target', process.argv[2] === '--debug' ? 'debug' : 'release', 'trace7-server')
process.env.TRACE7_SERVER = binary

test('preview, copy once and resume a verified legacy deal without changing its old steps', async t => {
  const database = await testDB(t)
  const { db, url } = database
  const env = { TRACE7_BACKEND: 'native', PATH: '/usr/bin:/bin', DATABASE_URL: url }
  const cli = command => execFileSync(binary, [command], { env, encoding: 'utf8', stdio: 'pipe', timeout: 10000 })
  const first = await localServer(t, env, database)
  const seats = {}
  for (const side of ['corp', 'runner']) {
    const player = await first.peer(side)
    player.ws.close()
    seats[side] = { ...peerSeat(side), deck: decks['starter-' + side] }
    await saveTiming(db, seats[side].owner, side, { manualWindows: true })
  }
  assert.throws(() => cli('--check-active'), /writer holds the PostgreSQL lock/)
  await first.stop()
  const store = matchStore(db)
  async function deal(room) {
    const m = await store.create(seats, 'Import', { room, seed: 'native-transfer-' + room })
    await store.saveRoom({ id: room, format: 'starter', private: true, title: 'Import', seats, match: m.id })
    return m
  }
  const m = await deal('opening')
  const initial = (await store.head(m)).frame.corp
  await store.move(m, 'corp', initial.actions.find(a => a.kind === 'mulligan').key)
  const expected = (await store.head(m)).frame.runner
  async function advance(match, kinds) {
    for (const kind of kinds) {
      const { frame } = await store.head(match)
      const side = frame.corp.decision
      const choice = frame[side].actions.find(a => a.kind === kind && (kind !== 'play' || a.server === 'new'))
      assert.ok(choice, 'Expected ' + kind + ' at ' + frame.corp.phase)
      await store.move(match, side, choice.key)
    }
  }
  const pass = ['continue', 'continue']
  const opening = ['keep', 'mulligan', ...pass, ...pass]
  const discard = await deal('discard')
  await advance(discard, [...opening, 'credit', ...pass, 'draw', ...pass, 'credit', ...pass, 'end-turn'])
  const beforeDiscard = (await store.head(discard)).frame.corp
  // A legal install is outside the supported replay sequence. The entire
  // branch, including its verifiable opening, must remain in the old store.
  const install = await deal('install')
  await advance(install, [...opening, 'play'])
  const wrong = await deal('wrong')
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{seed}',to_jsonb('another'::text))::text WHERE id=$1", [wrong.id])
  const steps = async () => (await db.query('SELECT id,rev,parent,frame FROM steps ORDER BY id,rev')).rows
  const original = await steps()
  assert.match(cli('--check-active'), /Verified 2 active games, skipped 2 unsupported/)
  for (const table of ['native_matches', 'native_rooms', 'native_steps'])
    assert.equal((await db.query('SELECT 1 FROM ' + table)).rowCount, 0)
  assert.match(cli('--import-active'), /Copied 2 active games, skipped 2 unsupported/)
  assert.match(cli('--import-active'), /Copied 0 active games, skipped 2 unsupported/)
  assert.deepEqual((await db.query('SELECT DISTINCT id FROM native_steps')).rows.map(r => r.id).sort(),
    [m.id, discard.id].sort())
  const next = await localServer(t, env, database)
  const corp = await next.peer('corp')
  const runner = await next.peer('runner')
  const { watch, stamp } = session(m.id)
  const board = await watch(corp)
  assert.equal(board.view.phase, 'mulligan')
  assert.equal(board.view.runner.hand.some(f => f.id), false)
  const turn = await watch(runner)
  assert.equal(turn.step, m.head)
  assert.equal(turn.view.decision, 'runner')
  assert.equal(turn.brief.at, m.at)
  assert.deepEqual(turn.view.runner.hand.map(f => f.id), expected.runner.hand.map(f => f.id))
  const keep = turn.view.actions.find(a => a.kind === 'keep')
  const revision = await runner.send('move', { ...stamp(turn), key: keep.key })
  assert.equal(revision, board.brief.revision + 1)
  const live = await watch(corp)
  assert.equal(live.view.decision, 'corp')
  assert.equal(live.brief.at, m.at)
  assert.equal(live.view.logCount, turn.view.logCount + live.view.log.length)
  assert.equal(live.view.manualWindows, true)
  const prompt = await session(discard.id).watch(corp)
  assert.equal(prompt.step, discard.head)
  assert.equal(prompt.view.phase, beforeDiscard.phase)
  assert.equal(prompt.view.corp.credits, beforeDiscard.corp.credits)
  assert.deepEqual(prompt.view.corp.hand.map(f => f.id), beforeDiscard.corp.hand.map(f => f.id))
  const choices = view => view.actions.map(a => [a.kind, a.id, a.discardCount])
  assert.deepEqual(choices(prompt.view), choices(beforeDiscard))
  const waiting = await session(discard.id).watch(runner)
  assert.equal(waiting.view.corp.hand.some(f => f.id), false)
  assert.deepEqual(await steps(), original)
  corp.ws.close()
  runner.ws.close()
})

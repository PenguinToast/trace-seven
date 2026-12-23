// From game/, after building the native server:
// ./postgres run node --experimental-strip-types rust/checkHeist.mjs [--debug]
import assert from 'node:assert/strict'
import { lstatSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { Match } from '../engine.ts'
import { drawOpponent } from '../heist/corp.ts'
import { openerFor } from '../heist/kits.ts'
import { emptyCollection, heistEdition, jobName, planHeist, supplyFor } from '../heist/model.ts'
import { heistDeal } from '../heist/setup.ts'
import { localServer, testDB } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkHeist.mjs [--debug]')
process.env.TRACE7_SERVER = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'

const opening = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
const route = { ...planHeist(opening.signature, 1, 1, opening.job), ...supplyFor(emptyCollection) }

function safe(snapshot, seeds) {
  const data = JSON.stringify(snapshot)
  for (const seed of seeds) assert(!data.includes(seed), 'The server disclosed a private deal key')
  for (const key of ['seed', 'heistSeed', 'heistIntel', 'setup', 'heistReveal', 'opponentDecklist']) {
    assert.equal(snapshot[key], undefined, key)
    assert.equal(snapshot.brief[key], undefined, key)
  }
  assert(snapshot.view.corp.hand.length > 0)
  assert(snapshot.view.corp.hand.every(card => !card.id))
  assert(!snapshot.view.corp.deckOrder && !snapshot.view.runner.deckOrder)
}

// Use private metadata only as input to the independent TypeScript deal.
// Neither the unscouted plan nor server seeds belong on the socket.
async function reference(db, id, last, sideboard) {
  const { rows } = await db.query(`
    SELECT data->>'seed' AS seed,data->>'heistSeed' AS draw
      FROM native_matches WHERE id=$1`, [id])
  assert.equal(rows.length, 1)
  const { seed, draw } = rows[0]
  assert(seed && draw)
  const heist = { ...route, ...drawOpponent(draw, emptyCollection, last), ...(sideboard && { sideboard }) }
  const { corp, runner, setup } = heistDeal(heist, draw)
  const oracle = new Match(seed, corp, runner, { setup, heist })
  function compare(snapshot) {
    const { brief, view } = snapshot
    const expected = oracle.project('runner')
    safe(snapshot, [seed, draw])
    assert.equal(brief.title, 'Heist · ' + jobName(heist))
    assert.equal(brief.level, 1)
    assert.equal(brief.side, 'runner')
    assert.deepEqual(brief.heist, heist)
    assert.deepEqual(snapshot.decklist, runner.cards)
    assert.deepEqual(view.heist, expected.heist)
    for (const field of ['phase', 'active', 'decision']) assert.equal(view[field], expected[field], field)
    for (const side of ['corp', 'runner']) {
      assert.equal(view[side].identity.id, expected[side].identity.id)
      for (const field of ['credits', 'clicks', 'points'])
        assert.equal(view[side][field], expected[side][field], side + '.' + field)
    }
    assert.deepEqual(view.runner.hand.map(c => c.id), expected.runner.hand.map(c => c.id))
  }
  function pick(kind) {
    const action = oracle.project('runner').actions.find(a => a.kind === kind)
    assert(action)
    oracle.apply('runner', action.key)
  }
  return { seed, draw, heist, compare, pick }
}

test('Heist entry, partial redraw, recovery, abandonment and fresh deal', { timeout: 45000 }, async t => {
  const data = await testDB(t)
  const server = await localServer(t, { TRACE7_BACKEND: 'native', GAME_MULTI_ACTIVE: '', PATH: '/usr/bin:/bin' }, data)
  let player = await server.peer('pilot')
  const start = (heist = opening) => player.send('solo', { heist })
  for (const patch of [
    { runner: 'sable' }, { division: 'au' }, { corp: 'nbn' }, { lead: 'swift' }, { kitCount: 9 },
    { suppliers: [] }, { signature: 'swift' }, { contact: 'courier' }, { gear: [] },
    { sideboard: ['tailgate', 'tailgate', 'tailgate', 'tread_lightly', 'vrcation', 'vrcation'] },
  ]) await assert.rejects(start({ ...opening, ...patch }))
  assert.equal((await data.db.query('SELECT 1 FROM native_matches')).rowCount, 0)

  const match = await start()
  const { watch, stamp, move } = soloSession(match)
  const initial = await watch(player)
  const first = await reference(data.db, match)
  first.compare(initial)
  assert.deepEqual(initial.view.actions.map(a => a.kind), ['keep', 'mulligan'])
  await assert.rejects(start(), /Finish your current heist/)
  await move(player, 'mulligan')
  first.pick('mulligan')
  const drawn = await watch(player)
  first.compare(drawn)
  assert.deepEqual(drawn.view.runner.hand.slice(0, 2), initial.view.runner.hand.slice(0, 2))
  assert(!drawn.view.actions.some(a => a.kind === 'mulligan'))
  await server.restart()
  player = await server.peer('pilot')
  assert.deepEqual(await watch(player), drawn)

  const other = await server.peer('observer')
  await assert.rejects(watch(other))
  await move(player, 'credit')
  const live = await watch(player)
  const stale = stamp(initial)
  assert(live.brief.revision > stale.revision)
  const abandon = patch => player.send('abandonHeist', { ...stale, ...patch })
  await assert.rejects(other.send('abandonHeist', stale))
  for (const revision of [undefined, '0', -1, 0.5, live.brief.revision + 1])
    await assert.rejects(abandon({ revision }), /board changed/i)
  await assert.rejects(abandon({ branch: live.brief.branch + 1 }), /board changed/i)
  assert.deepEqual(await watch(player), live)
  // A previously viewed revision on the same branch abandons current play.
  await abandon()
  const finished = await watch(player)
  safe(finished, [first.seed, first.draw])
  assert.equal(finished.brief.winner, 'corp')
  assert.equal(finished.brief.heistAbandoned, true)
  assert.equal(finished.brief.revision, live.brief.revision + 1)
  assert.equal(finished.brief.shared, false)
  for (const perspective of ['corp', 'omni']) {
    await assert.rejects(player.send('replay', { match, perspective }), /share/)
    await assert.rejects(player.send('setReplayLink', {
      ...stamp(finished), key: null, perspective, guests: true,
    }), /own view/)
  }
  await assert.rejects(abandon())
  await assert.rejects(start({ previous: match }), /cannot advance/)
  const sideboard = openerFor(route, 'tread_lightly')
  const retry = await start({ ...opening, sideboard })
  assert.notEqual(retry, match)
  const reset = await reference(data.db, retry, first.heist.corp, sideboard)
  assert(reset.draw !== first.draw)
  assert.notEqual(reset.heist.corp, first.heist.corp)
  const returned = soloSession(retry)
  const fresh = await returned.watch(player)
  reset.compare(fresh)
  assert(fresh.brief.at > initial.brief.at)
  assert.equal(fresh.brief.heistAbandoned, undefined)
  assert.equal(fresh.view.runner.hand[1].id, sideboard[0])
  await assert.rejects(abandon())
  await returned.move(player, 'keep')
  reset.pick('keep')
  reset.compare(await returned.watch(player))
})

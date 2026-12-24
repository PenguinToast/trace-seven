// Generate synthetic TypeScript saves in an isolated PostgreSQL schema.
// Exercise read-only inventory, offline imports and first-watch conversion.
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

test('verify and resume legacy branches and solo games without changing their source saves', async t => {
  const database = await testDB(t)
  const { db, url } = database
  const env = { PATH: '/usr/bin:/bin', DATABASE_URL: url }
  const cli = command => execFileSync(binary, [command], { env, encoding: 'utf8', stdio: 'pipe', timeout: 30000 })
  const first = await localServer(t, env, database)
  const seats = {}
  for (const side of ['corp', 'runner']) {
    const player = await first.peer(side)
    player.ws.close()
    seats[side] = { ...peerSeat(side), deck: decks['starter-' + side] }
    await saveTiming(db, seats[side].owner, side, { manualWindows: true })
  }
  assert.match(cli('--check-legacy'), /Checked 0 active games, blocked 0\./)
  for (const command of ['--check-active', '--import-active', '--import-verified'])
    assert.throws(() => cli(command), /writer holds the PostgreSQL lock/)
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
  // Cross the old opening-only limit with a hidden installation and a
  // revision gap. Only the actual parents of the accepted branch survive.
  const install = await deal('install')
  await advance(install, [...opening, 'play', ...pass])
  const fork = install.head
  await advance(install, ['credit'])
  const abandoned = install.head
  await store.requestRewind(install, 'corp', fork)
  if (install.rewind) await store.answerRewind(install, 'runner', install.rewind.proposal, true)
  assert.equal(install.head, fork)
  assert.ok(install.branch > 0)
  await advance(install, ['credit', ...pass, 'credit', ...pass, 'end-turn', ...pass, ...pass, ...pass])
  assert.ok(install.head > 17)
  const beforeInstall = (await store.head(install)).frame
  const ice = view => view.servers.find(s => s.id === 'remote1').ice[0]
  assert.equal(ice(beforeInstall.corp).id, 'palisade')
  assert.equal(ice(beforeInstall.runner).id, undefined)
  assert.equal(beforeInstall.runner.decision, 'runner')
  function skirmish(seed) {
    return store.create({
      corp: seats.corp,
      runner: { owner: 'AI', name: 'Operator', ready: true, deck: decks['starter-runner'] },
    }, 'Skirmish', { level: 1, seed })
  }
  const solo = await skirmish('native-transfer-solo')
  const expired = await deal('expired')
  await store.save({ ...expired, openExpiresAt: 1 })
  const steps = async () => (await db.query('SELECT id,rev,parent,side,frame FROM steps ORDER BY id,rev')).rows
  const original = await steps()
  const matches = async () => (await db.query('SELECT id,data FROM matches ORDER BY id')).rows
  const saved = await matches()
  async function empty() {
    for (const table of ['native_matches', 'native_rooms', 'native_steps'])
      assert.equal((await db.query('SELECT 1 FROM ' + table)).rowCount, 0, table)
  }
  const inventory = cli('--check-legacy')
  assert.match(inventory, /Expired or pruned 1\. Already copied 0\. Eligible 4\./)
  assert.match(inventory, /Checked 4 active games, blocked 0\./)
  await empty()
  function blocked(command, id) {
    assert.throws(() => cli(command), error => {
      assert.ok(error.status > 0)
      assert.match(error.stderr, /Verified 3 active games, blocked 1\. No games copied\./)
      assert.ok(!error.stderr.includes(id))
      return true
    })
  }
  // Valid frames cannot authorize a different deal or random stream.
  await store.save({ ...m, seed: 'another' })
  blocked('--check-legacy', m.id)
  await store.save(m)
  // Damage one ancestor while leaving the head intact. A single bad
  // recording must block the entire batch, even in write mode.
  const ancestor = original.find(row => row.id === install.id && row.rev === fork)
  const corrupt = Buffer.from(ancestor.frame)
  assert.ok(corrupt.length)
  corrupt[corrupt.length - 1] ^= 1
  const replace = frame => db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [install.id, fork, frame])
  await replace(corrupt)
  for (const command of ['--check-legacy', '--check-active', '--import-active']) {
    blocked(command, install.id)
    await empty()
  }
  await replace(ancestor.frame)
  assert.match(cli('--check-active'), /Verified 4 active games, blocked 0\./)
  await empty()
  assert.match(cli('--import-active'), /Copied 4 active games, blocked 0\./)
  assert.match(cli('--import-active'), /Copied 0 active games, blocked 0\./)
  assert.equal(JSON.parse(cli('--check-saves')).blocked, 0)
  assert.deepEqual(await matches(), saved)
  assert.deepEqual(await steps(), original)
  assert.deepEqual((await db.query('SELECT DISTINCT id FROM native_steps')).rows.map(r => r.id).sort(),
    [m.id, discard.id, install.id, solo.id].sort())
  assert.equal((await db.query('SELECT 1 FROM native_steps WHERE id=$1 AND rev=$2', [install.id, abandoned])).rowCount, 0)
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
  const stale = expected.actions.find(a => a.kind === 'keep')
  assert.notEqual(keep.key, stale.key)
  await assert.rejects(runner.send('move', { ...stamp(turn), key: stale.key }))
  assert.equal((await watch(runner)).step, m.head)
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
  corp.ws.close()
  runner.ws.close()
  await next.restart()
  const resumedCorp = await next.peer('corp')
  const resumedRunner = await next.peer('runner')
  const line = session(install.id)
  assert.equal(ice((await line.watch(resumedCorp)).view).id, ice(beforeInstall.corp).id)
  const restored = await line.watch(resumedRunner)
  assert.equal(restored.step, install.head)
  assert.equal(restored.brief.branch, install.branch)
  assert.equal(ice(restored.view).id, undefined)
  assert.equal(restored.view.runner.credits, beforeInstall.runner.runner.credits)
  assert.equal(restored.view.runner.clicks, beforeInstall.runner.runner.clicks)
  const credit = restored.view.actions.find(a => a.kind === 'credit')
  await resumedRunner.send('move', { ...line.stamp(restored), key: credit.key })
  const earned = await line.watch(resumedRunner)
  assert.equal(earned.view.runner.credits, beforeInstall.runner.runner.credits + 1)
  assert.equal(earned.view.runner.clicks, beforeInstall.runner.runner.clicks - 1)
  assert.equal((await watch(resumedCorp)).step, live.step)

  const practice = session(solo.id)
  await assert.rejects(practice.watch(resumedRunner))
  await practice.move(resumedCorp, 'keep')
  let reply = await practice.watch(resumedCorp)
  for (let tries = 0; reply.view.decision !== 'corp' && tries < 100; tries++) {
    await new Promise(resolve => setTimeout(resolve, 50))
    reply = await practice.watch(resumedCorp)
  }
  assert.ok(reply.step >= solo.head + 2)
  assert.equal(reply.view.decision, 'corp')
  assert.equal(reply.view.runner.hand.some(f => f.id), false)
  assert.deepEqual(await steps(), original)
  assert.deepEqual(await matches(), saved)
  resumedCorp.ws.close()
  resumedRunner.ws.close()
  await next.stop()

  await t.test('explicit partial import keeps blocked games read-only until a successful retry', async t => {
    const ready = await deal('ready')
    const pending = await deal('pending')
    await advance(ready, ['keep'])
    await advance(pending, ['keep'])
    const old = (await store.head(pending)).frame.runner
    // The signed boards are still readable, but the mismatched deal must
    // roll back every native write for this game, including its room.
    await store.save({ ...pending, seed: 'unverified' })
    const source = await matches()
    const frames = await steps()
    for (const committed of [1, 0]) {
      assert.throws(() => cli('--import-verified'), error => {
        assert.ok(error.status > 0)
        assert.ok(error.stderr.includes(`Incomplete import. Committed ${committed} active games, blocked 1.`))
        assert.ok(!error.stderr.includes(pending.id))
        return true
      })
      assert.deepEqual(await matches(), source)
      assert.deepEqual(await steps(), frames)
      const copied = await db.query('SELECT id FROM native_matches WHERE id IN ($1,$2)', [ready.id, pending.id])
      assert.deepEqual(copied.rows, [{ id: ready.id }])
      const rooms = await db.query('SELECT id FROM native_rooms WHERE id IN ($1,$2)', [ready.room, pending.room])
      assert.deepEqual(rooms.rows, [{ id: ready.room }])
      const history = await db.query('SELECT id,rev FROM native_steps WHERE id IN ($1,$2) ORDER BY rev', [ready.id, pending.id])
      assert.deepEqual(history.rows, [{ id: ready.id, rev: 0 }, { id: ready.id, rev: ready.head }])
    }
    async function listedOnce(player, game, readOnly) {
      const listings = (await player.send('openMatches')).filter(b => b.id === game.id)
      assert.equal(listings.length, 1)
      assert.equal(listings[0].readOnly === true, readOnly)
    }
    const partial = await localServer(t, env, database)
    const player = await partial.peer('runner')
    await listedOnce(player, ready, false)
    await listedOnce(player, pending, true)
    const line = session(pending.id)
    const archived = await line.watch(player)
    assert.equal(archived.readOnly, true)
    assert.equal(archived.undo, false)
    assert.equal(archived.view.corp.hand.some(f => f.id), false)
    assert.deepEqual(archived.view.runner.hand.map(f => f.id), old.runner.hand.map(f => f.id))
    const key = old.actions.find(a => a.kind === 'keep').key
    await assert.rejects(player.send('move', { ...line.stamp(archived), key }))
    const active = session(ready.id)
    await active.move(player, 'keep')
    const progressed = await active.watch(player)
    assert.ok(progressed.step > ready.head)
    player.ws.close()
    await partial.stop()

    // Fix just the blocked source. A retry must leave the native moves
    // played since the first import intact and retire the read-only entry.
    await store.save(pending)
    assert.match(cli('--import-verified'), /Copied 1 active games, blocked 0\./)
    assert.match(cli('--import-verified'), /Copied 0 active games, blocked 0\./)
    assert.match(cli('--check-legacy'), /Already copied 6\. Eligible 0\./)
    const repaired = await localServer(t, env, database)
    const rejoined = await repaired.peer('runner')
    await listedOnce(rejoined, pending, false)
    assert.equal((await active.watch(rejoined)).step, progressed.step)
    const resumed = await line.watch(rejoined)
    assert.notEqual(resumed.readOnly, true)
    assert.equal(resumed.step, pending.head)
    await line.move(rejoined, 'keep')
    assert.ok((await line.watch(rejoined)).step > pending.head)
    assert.deepEqual(await steps(), frames)
    rejoined.ws.close()
    await repaired.stop()
  })

  await t.test('Smart movement at an unprotected server waits for the Runner to jack out', async t => {
    for (const side of ['corp', 'runner'])
      await saveTiming(db, seats[side].owner, side, { manualWindows: false })
    const movement = await deal('movement')
    await advance(movement, ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn'])
    const before = (await store.head(movement)).frame.runner
    assert.equal(before.servers.find(s => s.id === 'rd').ice.length, 0)
    const run = before.actions.find(a => a.kind === 'run' && a.server === 'rd')
    await store.move(movement, 'runner', run.key)
    const source = (await store.head(movement)).frame.runner
    const kinds = view => view.actions.map(a => a.kind)
    assert.equal(source.manualWindows, false)
    assert.equal(source.run.phase, 'movement')
    assert.deepEqual(source.movementChoice, { state: 'open' })
    assert.deepEqual(kinds(source), ['continue', 'jack-out'])
    assert.equal(source.runner.clicks, before.runner.clicks - 1)
    const frames = await steps()

    assert.match(cli('--import-active'), /Copied 1 active games, blocked 0\./)
    const server = await localServer(t, env, database)
    const runner = await server.peer('runner')
    const corp = await server.peer('corp')
    const line = session(movement.id)
    const choice = await line.watch(runner)
    assert.equal(choice.step, movement.head)
    assert.equal(choice.view.decision, 'runner')
    assert.equal(choice.view.manualWindows, false)
    assert.equal(choice.view.run.server, source.run.server)
    assert.equal(choice.view.run.phase, source.run.phase)
    assert.deepEqual(choice.view.movementChoice, source.movementChoice)
    assert.deepEqual(kinds(choice.view), kinds(source))
    assert.equal((await line.watch(corp)).view.movementChoice, undefined)
    const leave = choice.view.actions.find(a => a.kind === 'jack-out')
    const revision = await runner.send('move', { ...line.stamp(choice), key: leave.key })
    assert.equal(revision, choice.brief.revision + 1)
    function checkExit({ view, step }) {
      assert.equal(step, revision)
      assert.equal(view.run, undefined)
      assert.equal(view.movementChoice, undefined)
      assert.equal(view.phase, 'action')
      assert.equal(view.decision, 'runner')
      assert.equal(view.runner.clicks, source.runner.clicks)
      assert.equal(view.runner.credits, source.runner.credits)
      assert.ok(view.actions.some(a => a.kind === 'credit'))
    }
    checkExit(await line.watch(runner))
    runner.ws.close()
    corp.ws.close()
    await server.restart()
    const rejoined = await server.peer('runner')
    checkExit(await line.watch(rejoined))
    assert.deepEqual(await steps(), frames)
    rejoined.ws.close()
    await server.stop()
  })

  await t.test('only an authorized first watch converts a solo game, once across tabs and restart', async t => {
    await saveTiming(db, seats.corp.owner, 'corp', { manualWindows: false })
    const target = await skirmish('first-watch')
    const untouched = await skirmish('other-save')
    const room = await deal('online-room')
    const closed = await skirmish('expired-before-resume')
    await store.save({ ...closed, openExpiresAt: 1 })
    const unverified = await skirmish('broken-watch')
    await advance(unverified, ['keep'])
    await store.save({ ...unverified, seed: 'wrong-deal' })
    // Simulate the first Rust start on this disposable database. Earlier
    // subtests started Rust before creating their reference recordings.
    await db.query("DELETE FROM native_bootstrap WHERE task='rooms'")
    await advance(target, ['keep', 'keep'])
    const source = (await store.head(target)).frame.corp
    const oldCredit = source.actions.find(a => a.kind === 'credit')
    assert.ok(oldCredit)
    const frames = await steps()
    const saved = await matches()
    const ids = [target.id, untouched.id, closed.id, unverified.id]
    const copies = async () => (await db.query('SELECT id FROM native_matches WHERE id=ANY($1)', [ids])).rows
    const history = async () => (await db.query(
      'SELECT id,rev,parent FROM native_steps WHERE id=ANY($1) ORDER BY rev', [ids])).rows
    const line = session(target.id)

    // Exercise the production startup path with outstanding TypeScript
    // saves. No offline importer runs between creating them and reconnecting.
    const replica = () => localServer(t, { ...env, GAME_MULTI_ACTIVE: '1' }, database)
    const [server, other] = await Promise.all([replica(), replica()])
    assert.equal((await db.query('SELECT FROM native_rooms WHERE id=$1', [room.room])).rowCount, 1)
    assert.equal((await db.query('SELECT FROM native_matches WHERE id=$1', [room.id])).rowCount, 1)
    const first = await server.peer('corp')
    const second = await other.peer('corp')
    await assert.rejects(session(closed.id).watch(first))
    const blocked = await session(unverified.id).watch(first)
    assert.equal(blocked.readOnly, true)
    assert.deepEqual(blocked.view.actions, [])
    const stranger = await server.peer('runner')
    const listings = async player => (await player.send('openMatches')).filter(b => b.id === target.id)
    assert.equal((await listings(first)).length, 1)
    assert.deepEqual(await listings(stranger), [])
    await assert.rejects(line.watch(stranger))
    await first.send('log', { match: target.id, branch: target.branch, revision: target.revision })
    assert.deepEqual(await copies(), [])
    assert.deepEqual(await history(), [])

    const [a, b] = await Promise.all([line.watch(first), line.watch(second)])
    for (const board of [a, b]) {
      assert.notEqual(board.readOnly, true)
      assert.equal(board.step, target.head)
      assert.equal(board.brief.branch, target.branch)
      assert.equal(board.brief.revision, target.revision + 1)
      assert.deepEqual(board.view.corp.hand.map(f => f.id), source.corp.hand.map(f => f.id))
      assert.equal(board.view.runner.hand.some(f => f.id), false)
    }
    const ancestors = frames.filter(f => f.id === target.id).map(({ id, rev, parent }) => ({ id, rev, parent }))
    assert.deepEqual(await copies(), [{ id: target.id }])
    assert.deepEqual(await history(), ancestors)
    await assert.rejects(line.watch(stranger))
    await assert.rejects(first.send('move', { ...line.stamp(a), key: oldCredit.key }))
    const credit = b.view.actions.find(action => action.kind === 'credit')
    const revision = await second.send('move', { ...line.stamp(b), key: credit.key })
    assert.equal(revision, b.brief.revision + 1)
    for (const p of [first, second, stranger]) p.ws.close()
    await other.stop()
    await server.restart()

    const rejoined = await server.peer('corp')
    const resumed = await line.watch(rejoined)
    assert.equal(resumed.step, revision)
    assert.equal(resumed.brief.revision, revision)
    assert.equal(resumed.view.corp.credits, source.corp.credits + 1)
    assert.equal(resumed.view.corp.clicks, source.corp.clicks - 1)
    const entries = await listings(rejoined)
    assert.equal(entries.length, 1)
    assert.notEqual(entries[0].readOnly, true)
    assert.deepEqual(await copies(), [{ id: target.id }])
    assert.deepEqual(await history(), [...ancestors, { id: target.id, rev: revision, parent: target.head }])
    assert.deepEqual(await steps(), frames)
    assert.deepEqual(await matches(), saved)
    rejoined.ws.close()
    await server.stop()
  })
})

// ./postgres run node --experimental-strip-types rust/checkResume.mjs [--debug]
// Exercise a real server and its save verifier in one disposable schema.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { lstatSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { decks } from '../catalog.ts'
import { saveTiming } from '../server/accounts/timing.ts'
import { localServer, peerSeat, session, testDB } from '../tests/server/testServer.ts'
import { openings, prepareOpenings } from './seeded.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkResume.mjs [--debug]')
const binary = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'
process.env.TRACE7_SERVER = binary
prepareOpenings()

test('checked saves preserve private choices, branches and solo ownership across replicas', { timeout: 90_000 }, async t => {
  const database = await testDB(t)
  const { db, url } = database
  const env = { PATH: '/usr/bin:/bin', DATABASE_URL: url, GAME_MULTI_ACTIVE: '1' }
  const boot = () => localServer(t, env, database)
  const first = await boot()
  const seats = {}
  for (const side of ['corp', 'runner']) {
    const player = await first.peer(side)
    player.ws.close()
    seats[side] = { ...peerSeat(side), deck: decks['starter-' + side] }
    await saveTiming(db, seats[side].owner, side, { manualWindows: true })
  }
  await first.stop()
  const deals = ['discard', 'install'].map(room => ({
    seats, title: room, options: { room, seed: 'native-transfer-' + room },
  }))
  const [discard, install, solo] = await openings(database, [...deals, {
    seats: { corp: seats.corp, runner: {
      owner: 'AI', name: 'Operator', account: false, ready: true, deck: decks['starter-runner'],
    } },
    title: 'Skirmish', options: { level: 1, seed: 'native-transfer-solo' },
  }])
  const [left, right] = await Promise.all([boot(), boot()])
  const peers = { corp: await left.peer('corp'), runner: await right.peer('runner') }
  const gap = session(install)
  const prompt = session(discard)
  async function advance(line, kinds) {
    for (const kind of kinds) {
      const side = (await line.watch(peers.corp)).view.decision
      const board = await line.watch(peers[side])
      const action = board.view.actions.find(a => a.kind === kind && (kind !== 'play' || a.server === 'new'))
      assert.ok(action, 'Expected ' + kind + ' in ' + board.view.phase)
      await peers[side].send('move', { ...line.stamp(board), key: action.key })
    }
  }
  const pass = ['continue', 'continue']
  const start = ['keep', 'mulligan', ...pass, ...pass]
  await advance(prompt, [...start, 'credit', ...pass, 'draw', ...pass, 'credit', ...pass, 'end-turn'])
  const pending = await prompt.watch(peers.corp)
  const choices = board => board.view.actions.map(a => [a.kind, a.id, a.discardCount])
  assert.equal(pending.view.actions.length, pending.view.corp.hand.length)
  assert(pending.view.actions.every(a => a.kind === 'select' && a.discardCount === 2))
  assert((await prompt.watch(peers.runner)).view.corp.hand.every(card => !card.id))
  await advance(gap, [...start, 'play', ...pass])
  const fork = await gap.watch(peers.corp)
  const old = fork.view.actions.find(a => a.kind === 'credit')
  await advance(gap, ['credit'])
  await peers.corp.send('rewind', { ...gap.stamp(await gap.watch(peers.corp)), to: fork.step })
  const vote = await gap.watch(peers.runner)
  if (vote.rewind) await peers.runner.send('answer', {
    ...gap.stamp(vote), proposal: vote.rewind.proposal, agree: true,
  })
  const restored = await gap.watch(peers.corp)
  assert.equal(restored.step, fork.step)
  assert(restored.brief.branch > fork.brief.branch)
  await assert.rejects(peers.corp.send('move', { ...gap.stamp(restored), key: old.key }))
  await advance(gap, ['credit', ...pass, 'credit', ...pass, 'end-turn', ...pass, ...pass, ...pass])
  const before = await gap.watch(peers.runner)
  assert(before.step > 17)
  assert.equal(before.view.decision, 'runner')
  for (const peer of Object.values(peers)) peer.ws.close()
  await Promise.all([left.stop(), right.stop()])

  // Damage a retained ancestor, leaving the live head intact. The checker
  // must report only aggregate counts and never modify either recording.
  const verify = blocked => {
    const result = spawnSync(binary, ['--check-saves'], { env, encoding: 'utf8', timeout: 30_000 })
    assert.equal(result.status, blocked ? 1 : 0)
    const counts = JSON.parse(result.stdout)
    assert.deepEqual(Object.keys(counts).sort(), ['blocked', 'refreshed', 'unchanged'])
    assert.equal(counts.blocked, blocked)
    assert.equal(counts.blocked + counts.refreshed + counts.unchanged, 3)
  }
  const steps = async () => (await db.query('SELECT id,rev,parent,frame FROM native_steps ORDER BY id,rev')).rows
  const original = await steps()
  const good = original.find(row => row.id === install && row.rev === fork.step).frame
  assert(good.length)
  const damaged = Buffer.from(good)
  damaged[damaged.length - 1] ^= 1
  const replace = frame => db.query('UPDATE native_steps SET frame=$3 WHERE id=$1 AND rev=$2', [install, fork.step, frame])
  await replace(damaged)
  verify(1)
  await replace(good)
  verify(0)
  assert.deepEqual(await steps(), original)

  const [a, b] = await Promise.all([boot(), boot()])
  const corp = await a.peer('corp')
  const runner = await b.peer('runner')
  const next = await prompt.watch(corp)
  assert.equal(next.step, pending.step)
  assert.deepEqual(next.view.corp.hand, pending.view.corp.hand)
  assert.equal(next.view.phase, pending.view.phase)
  assert.equal(next.view.corp.credits, pending.view.corp.credits)
  assert.deepEqual(choices(next), choices(pending))
  assert((await prompt.watch(runner)).view.corp.hand.every(card => !card.id))
  const ice = board => board.view.servers.find(s => s.id === 'remote1').ice[0]
  assert.equal(ice(await gap.watch(corp)).id, 'palisade')
  const resumed = await gap.watch(runner)
  assert.equal(ice(resumed).id, undefined)
  assert.equal(resumed.step, before.step)
  assert.equal(resumed.brief.branch, before.brief.branch)
  await gap.move(runner, 'credit')
  assert.equal((await gap.watch(runner)).view.runner.credits, before.view.runner.credits + 1)
  assert.equal((await prompt.watch(corp)).step, pending.step)

  const practice = session(solo)
  await assert.rejects(practice.watch(runner))
  const listings = async p => (await p.send('openMatches')).filter(row => row.id === solo)
  assert.deepEqual(await listings(runner), [])
  const tab = await b.peer('corp')
  const [one, two] = await Promise.all([practice.watch(corp), practice.watch(tab)])
  assert.deepEqual(one.view.corp.hand, two.view.corp.hand)
  assert(one.view.runner.hand.every(card => !card.id))
  assert.equal((await listings(corp)).length, 1)
  await practice.move(tab, 'keep')
  let reply = await practice.watch(corp)
  for (let i = 0; reply.view.decision !== 'corp' && i < 100; i++) {
    await new Promise(resolve => setTimeout(resolve, 50))
    reply = await practice.watch(corp)
  }
  assert(reply.step >= 2)
  assert.equal(reply.view.decision, 'corp')
  for (const p of [corp, runner, tab]) p.ws.close()
  await Promise.all([a.stop(), b.stop()])
  verify(0)
})

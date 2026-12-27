// After building trace7-server, from game/:
// ./postgres run node --experimental-strip-types rust/checkTiming.mjs [--debug]
// Seed only the opening. Two authenticated sockets exercise the real server,
// including the decisions restored after a full process restart.
import assert from 'node:assert/strict'
import { lstatSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { decks } from '../catalog.ts'
import { validMessageData } from '../engine/messages.ts'
import { boardMove } from '../liveMove.ts'
import { rival, sides } from '../protocol.ts'
import { localServer, peerSeat, session } from '../tests/server/testServer.ts'
import { openings, prepareOpenings } from './seeded.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkTiming.mjs [--debug]')
const target = process.env.CARGO_TARGET_DIR || resolve(game, 'rust/target')
process.env.TRACE7_SERVER = resolve(target, process.argv[2] ? 'debug' : 'release', 'trace7-server')
prepareOpenings()

// Fixed stacks isolate the timing decision from the shuffle. Each physical
// copy is still dealt by the engine and must have the correct public handle.
const cases = {
  settings: {},
  queue: {},
  preparation: { corp: 'tithe', runner: 'unity', identity: 'arissana_rocha_nahu_street_artist' },
  early: { corp: 'csr_campaign', runner: 'no_free_lunch' },
  repeat: { corp: 'nico_campaign' },
  movement: { seed: 'native-transfer-movement' },
}

function opening(room, fixture) {
  const seats = {}
  for (const side of sides) {
    const deck = { ...decks['starter-' + side] }
    if (fixture[side]) deck.cards = { [fixture[side]]: 34 }
    if (side === 'runner' && fixture.identity) deck.identity = fixture.identity
    seats[side] = { ...peerSeat(side), deck }
  }
  return { seats, title: room, options: { room, private: true, seed: fixture.seed ?? 'timing-' + room } }
}

async function connect(server) {
  return { corp: await server.peer('corp'), runner: await server.peer('runner') }
}

function close(peers) {
  for (const side of sides) peers[side].ws.close()
}

function checkSeat(side, view, label) {
  assert.equal(view.side, side, label)
  assert(view[rival(side)].hand.every(card => !card.id), label)
  assert(!view.corp.deckOrder && !view.runner.deckOrder, label)
  if (view.decision !== side) assert.deepEqual(view.actions, [], label)
  for (const [domain, menu] of [['respond', view.responses], ['prepare', view.prepare?.actions], ['next', view.nextActions]]) {
    if (!menu) continue
    assert.equal(new Set(menu.map(a => a.key)).size, menu.length, label)
    for (const action of menu) {
      assert.match(action.key, new RegExp('^' + domain + '/\\d+\\.[\\w-]{43}$'), label)
      assert(validMessageData(action.labelMessage), label)
    }
  }
  if (view.prepared) assert(view.prepare.actions.some(a => a.key === view.prepared), label)
}

test('native timing controls stay private across restarts and rewinds', { timeout: 120000 }, async t => {
  const server = await localServer(t, { PATH: '/usr/bin:/bin' })
  let peers = await connect(server)
  t.after(() => close(peers))
  const deals = Object.entries(cases).map(([name, fixture]) => opening(name, fixture))
  const ids = await openings(server.database, deals)
  const games = Object.fromEntries(deals.map(({ title }, i) => [title, ids[i]]))
  const coverage = {
    seats: 0, private: 0, hold: 0, preference: 0, queue: 0, preparation: 0, cancelled: 0,
    early: 0, interrupted: 0, repeat: 0, response: 0, movement: 0, reconnect: 0, rewind: 0, stale: 0,
  }
  async function scenario(name, play) {
    const id = games[name]
    const { watch, stamp } = session(id)
    let boards
    const label = event => name + ' / ' + (boards?.corp.step ?? 0) + ' / ' + event
    async function check(event) {
      boards = Object.fromEntries(await Promise.all(sides.map(async side => [side, await watch(peers[side])])))
      const { rows: [saved] } = await server.db.query(
        "SELECT data->'head' AS head, data->'revision' AS revision, data->'branch' AS branch FROM native_matches WHERE id=$1", [id])
      for (const side of sides) {
        const state = boards[side]
        assert.equal(state.step, saved.head, label(event))
        assert.deepEqual(stamp(state), { match: id, revision: saved.revision, branch: saved.branch }, label(event))
        checkSeat(side, state.view, label(event + ' / ' + side))
        coverage.seats++
      }
      assert.equal(boards.corp.view.decision, boards.runner.view.decision, label(event))
    }
    async function move(side, pick, plan = {}, action = String(pick)) {
      const key = typeof pick === 'string' ? pick : pick(boards[side].view)?.key
      assert.ok(key, label(action))
      const fields = { ...stamp(boards[side]), ...boardMove(boards[side].view, key, plan) }
      const other = rival(side), active = boards[other]
      const revision = await peers[side].send('move', fields)
      await check(side + ' ' + action)
      assert.equal(boards[side].brief.revision, revision, label(action))
      // Off-turn preferences must preserve the opponent's signed offers.
      if (boards[other].step === active.step && active.view.decision === other) {
        assert.deepEqual(stamp(boards[other]), stamp(active))
        assert.deepEqual(boards[other].view, active.view)
        coverage.private++
      }
    }
    async function act(kind, terms = {}, plan) {
      const side = boards.corp.view.decision
      await move(side, v => v.actions.find(a => a.kind === kind && Object.entries(terms).every(([k, x]) => a[k] === x)), plan, kind)
    }
    async function sequence(...kinds) {
      for (const kind of kinds) await act(kind)
    }
    async function reconnect() {
      const before = boards
      close(peers)
      await server.restart()
      peers = await connect(server)
      await check('cold reconnect')
      for (const side of sides) {
        assert.deepEqual(stamp(boards[side]), stamp(before[side]))
        assert.equal(boards[side].step, before[side].step)
        assert.deepEqual(boards[side].view, before[side].view, label('restored ' + side))
      }
      coverage.reconnect++
    }
    function bookmark() {
      const side = boards.corp.view.decision
      const { step, brief, view } = boards[side]
      return { step, branch: brief.branch, side, oldKey: view.actions.find(a => a.kind === 'continue').key }
    }
    async function rewind(side, target) {
      const other = rival(side)
      await peers[side].send('rewind', { ...stamp(boards[side]), to: target.step })
      const vote = await watch(peers[other])
      if (vote.rewind) {
        await peers[other].send('answer', { ...stamp(vote), proposal: vote.rewind.proposal, agree: true })
      }
      await check('accepted rewind')
      assert.equal(boards.corp.step, target.step)
      assert.equal(boards.corp.brief.branch, target.branch + 1)
      coverage.rewind++
      // Even with a fresh revision stamp, the signed pass from the old
      // branch cannot release an answer or consume priority on the fork.
      assert.equal(target.side, side)
      const restored = boards[side]
      await assert.rejects(peers[side].send('move', { ...stamp(restored), key: target.oldKey }))
      await check('rejected stale pass')
      assert.deepEqual(stamp(boards[side]), stamp(restored))
      assert.equal(boards[side].step, target.step)
      assert.deepEqual(boards[side].view, restored.view)
      coverage.stale++
    }
    await check('opening')
    await sequence('keep', 'keep')
    await play({ move, act, sequence, reconnect, bookmark, rewind, view: side => boards[side].view })
  }

  await scenario('settings', async ({ move, view, reconnect }) => {
    await move('runner', 'hold')
    assert.equal(view('runner').holding, true)
    assert.equal(view('corp').holding, false)
    coverage.hold++
    await reconnect()
    await move('runner', 'hold')
    await move('runner', 'windows')
    assert.equal(view('runner').manualWindows, true)
    assert.equal(view('corp').manualWindows, false)
    coverage.preference++
    await move('runner', 'windows')
    await move('runner', 'funding')
    assert.equal(view('runner').manualFunding, true)
    coverage.preference++
    await move('runner', 'stop/response/always')
    assert.equal(view('runner').stops.response, 'always')
    coverage.preference++
    await reconnect()
    await move('corp', 'stop/response/always')
    assert.equal(view('corp').phase, 'response')
    await move('corp', 'hold')
    assert.ok(view('corp').holding)
    coverage.hold++
  })

  await scenario('queue', async ({ move, act, view, reconnect, bookmark, rewind }) => {
    await move('runner', 'stop/response/always')
    await move('corp', 'stop/response/always')
    const credits = view('corp').corp.credits
    await move('corp', v => v.nextActions.find(a => a.kind === 'credit'))
    assert.equal(view('corp').nextAction.kind, 'credit')
    assert.equal(view('runner').nextAction, undefined)
    coverage.queue++
    const queued = bookmark()
    await reconnect()
    await act('continue')
    assert.equal(view('corp').corp.credits, credits + 1)
    assert.equal(view('corp').nextAction, undefined)
    await rewind('runner', queued)
    assert.equal(view('corp').nextAction, undefined)
    await act('continue')
    assert.equal(view('corp').corp.credits, credits)
  })

  await scenario('movement', async ({ act, sequence, view, reconnect }) => {
    await act('play', { server: 'new' })
    await sequence('credit', 'credit', 'end-turn')
    const before = view('runner')
    assert.equal(before.servers.find(s => s.id === 'rd').ice.length, 0)
    await act('run', { server: 'rd' })
    await reconnect()
    const prompt = view('runner')
    assert.equal(prompt.manualWindows, false)
    assert.equal(prompt.run.phase, 'movement')
    assert.deepEqual(prompt.movementChoice, { state: 'open' })
    assert.deepEqual(prompt.actions.map(a => a.kind), ['continue', 'jack-out'])
    assert.equal(view('corp').movementChoice, undefined)
    assert.equal(prompt.runner.clicks, before.runner.clicks - 1)
    await act('jack-out')
    await reconnect()
    const after = view('runner')
    assert.equal(after.run, undefined)
    assert.equal(after.movementChoice, undefined)
    assert.equal(after.phase, 'action')
    assert.equal(after.decision, 'runner')
    assert.equal(after.runner.clicks, prompt.runner.clicks)
    assert.equal(after.runner.credits, prompt.runner.credits)
    assert(after.actions.some(a => a.kind === 'credit'))
    coverage.movement++
  })

  await scenario('preparation', async ({ move, act, sequence, view, reconnect }) => {
    await act('play', { server: 'hq' })
    await sequence('credit', 'credit', 'end-turn')
    await act('run', { server: 'hq' })
    const rez = v => v.prepare.actions.find(a => a.kind === 'rez' && a.id === 'tithe')
    const before = view('corp').corp.credits
    const price = rez(view('corp')).creditCost
    await move('corp', rez)
    assert.equal(view('corp').prepared, rez(view('corp')).key)
    assert.equal(view('runner').prepared, undefined)
    coverage.preparation++
    await reconnect()
    await move('corp', 'hold')
    assert.equal(view('corp').prepared, undefined)
    assert.equal(view('corp').corp.credits, before)
    coverage.cancelled++
    await move('corp', 'hold')
    await move('corp', rez)
    await act('continue')
    assert.equal(view('corp').corp.credits, before - price)
    assert.equal(view('corp').prepared, undefined)
    assert.equal(view('runner').servers.find(s => s.id === 'hq').ice[0].id, 'tithe')
  })

  const income = ['credit', 'credit', 'credit', 'credit']
  await scenario('early', async ({ move, act, sequence, view, reconnect, bookmark, rewind }) => {
    await act('play', { server: 'new' })
    await sequence('rez', 'credit', 'credit', 'end-turn', 'play', 'credit', 'credit', 'credit')
    await move('runner', 'stop/start-window/always')
    await act('end-turn')
    assert.equal(view('corp').earlyChoice.state, 'open')
    const cards = view('corp').corp.hand.length
    await act('choice', { earlyAnswer: true, answer: true })
    assert.equal(view('corp').earlyChoice.state, 'queued')
    assert.equal(view('runner').earlyChoice, undefined)
    assert.equal(view('corp').corp.hand.length, cards)
    coverage.early++
    const queued = bookmark()
    await reconnect()
    await act('continue')
    assert.equal(view('corp').corp.hand.length, cards + 2)
    assert.equal(view('corp').earlyChoice, undefined)
    await rewind('runner', queued)
    assert.equal(view('corp').earlyChoice.state, 'queued')
    await act('ability', { id: 'no_free_lunch' })
    assert.equal(view('corp').earlyChoice.state, 'interrupted')
    assert.equal(view('corp').earlyChoice.interruptedBy, 'no_free_lunch')
    assert.equal(view('runner').earlyChoice, undefined)
    coverage.interrupted++
    await reconnect()
    await act('continue')
    await act('choice', { earlyAnswer: true, answer: false })
    assert.equal(view('corp').corp.hand.length, cards + 1)
  })

  await scenario('repeat', async ({ move, act, sequence, view, reconnect }) => {
    await act('play', { server: 'new' })
    await sequence('credit', 'credit', 'end-turn', ...income, 'end-turn')
    await act('continue', { keepTurnPass: true }, { keepTurnPass: true })
    assert.deepEqual(view('corp').turnPasses, ['corp'])
    assert.equal(view('runner').turnPasses, undefined)
    await reconnect()
    for (let i = 0; i < 2; i++) {
      await sequence('credit', 'credit', 'credit', 'end-turn', 'select', ...income, 'end-turn')
      assert.equal(view('corp').phase, 'action')
      assert.deepEqual(view('corp').turnPasses, ['corp'])
      coverage.repeat++
    }
    await move('corp', 'forget-turn/corp')
    assert.ok(!view('corp').turnPasses?.length)
    await sequence('credit', 'credit', 'credit', 'end-turn', 'select')
    const rez = v => v.responses.find(a => a.kind === 'rez' && a.id === 'nico_campaign')
    const before = view('corp').corp.credits
    const price = rez(view('corp')).creditCost
    assert.ok(price > 0)
    await move('corp', rez)
    assert.equal(view('corp').corp.credits, before - price)
    assert.equal(view('runner').servers.find(s => s.id === 'remote1').root[0].id, 'nico_campaign')
    assert.equal(view('runner').decision, 'runner')
    coverage.response++
    await reconnect()
  })
  for (const [key, count] of Object.entries(coverage)) assert.ok(count > 0, 'Missing timing coverage for ' + key)
  console.log('Native timing checks', coverage)
})

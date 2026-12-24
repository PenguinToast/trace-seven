// After building trace7-server, from game/:
// ./postgres run node --experimental-strip-types rust/checkTiming.mjs [--debug]
// Only the opening is shared. TypeScript resolves each subsequent command
// through its match store while Rust receives signed commands over the wire.
import assert from 'node:assert/strict'
import { lstatSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { decks } from '../catalog.ts'
import { boardMoveKey, rival, sides } from '../protocol.ts'
import { matchStore } from '../server/matchStore.ts'
import { initializeDatabase } from '../server/initialize.ts'
import { snapshot } from '../server/model.ts'
import { localServer, peerSeat, session, testDB } from '../tests/server/testServer.ts'
import { controlsComparison } from './rules/controls.mjs'
import { projection } from './rules/projection.mjs'
import { difference } from './rules/structured.mjs'
import { openings, prepareOpenings } from './seeded.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkTiming.mjs [--debug]')
const binary = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'
process.env.TRACE7_SERVER = binary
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
  return { seats, title: room, options: { room, seed: fixture.seed ?? 'timing-' + room } }
}

async function connect(server) {
  return { corp: await server.peer('corp'), runner: await server.peer('runner') }
}

function close(peers) {
  for (const side of sides) peers[side].ws.close()
}

function compare(reference, native, label, mismatches) {
  const expected = reference.view, actual = native.view
  assert.equal(native.brief.branch, reference.brief.branch, label)
  assert.equal(actual[rival(actual.side)].hand.some(c => c.id), false, label)
  const detail = difference(projection(actual, { native: true }), projection(expected), label)
  if (detail) mismatches.push(detail)
  controlsComparison(expected, actual, (_, problem) => mismatches.push(label + ' ' + problem))
}

test('private timing controls across TypeScript and Rust server decisions', { timeout: 120000 }, async t => {
  const database = await testDB(t)
  const { url } = database
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  const env = { PATH: '/usr/bin:/bin', DATABASE_URL: url }
  const first = await localServer(t, env, database)
  close(await connect(first))
  await first.stop()
  const games = {}
  let store = matchStore(db)
  const deals = Object.entries(cases).map(([name, fixture]) => opening(name, fixture))
  const ids = await openings(database, deals)
  for (const [i, { title, seats, options }] of deals.entries()) {
    const m = await store.create(seats, title, options)
    await store.saveRoom({ id: title, format: 'starter', private: true, title, seats, match: m.id })
    games[title] = { m, id: ids[i] }
  }
  const server = await localServer(t, env, database)
  let peers = await connect(server)
  const mismatches = []
  const coverage = {
    seats: 0, private: 0, hold: 0, preference: 0, queue: 0, preparation: 0, cancelled: 0,
    early: 0, interrupted: 0, repeat: 0, response: 0, movement: 0, reconnect: 0, rewind: 0, stale: 0,
  }
  async function scenario(name, play) {
    let { m, id } = games[name]
    const { watch, stamp } = session(id)
    const ts = {}, rust = {}
    const label = event => `${name} / ${m.head} / ${event}`
    async function check(event) {
      const head = await store.head(m)
      await Promise.all(sides.map(async side => {
        ts[side] = snapshot(m, side, head)
        rust[side] = await watch(peers[side])
        compare(ts[side], rust[side], label(event + ' / ' + side), mismatches)
        coverage.seats++
      }))
    }
    async function move(side, pick, plan = {}, action = String(pick)) {
      const select = view => typeof pick === 'string' ? pick : pick(view)?.key
      const reference = select(ts[side].view), key = select(rust[side].view)
      assert.ok(reference && key, label(action))
      const fields = { ...stamp(rust[side]), key: boardMoveKey(key, plan), ...plan }
      const head = m.head, other = rival(side), active = rust[other]
      await store.move(m, side, reference, plan)
      await peers[side].send('move', fields)
      await check(side + ' ' + action)
      // Off-turn private updates must leave the opponent's actual signed
      // options usable. A key-free comparison alone cannot establish this.
      if (m.head === head && active.view.decision === other) {
        assert.deepEqual(stamp(rust[other]), stamp(active))
        assert.deepEqual(rust[other].view, active.view)
        coverage.private++
      }
    }
    async function act(kind, terms = {}, plan) {
      const side = ts.corp.view.decision
      await move(side, v => v.actions.find(a => a.kind === kind && Object.entries(terms).every(([k, x]) => a[k] === x)), plan, kind)
    }
    async function sequence(...kinds) {
      for (const kind of kinds) await act(kind)
    }
    async function reconnect() {
      close(peers)
      await server.restart()
      peers = await connect(server)
      store = matchStore(db)
      m = await store.get('matches', m.id)
      await check('cold reconnect')
      coverage.reconnect++
    }
    // Each backend supplies its own recorded step as the rewind target.
    function bookmark() {
      const side = ts.corp.view.decision
      const pass = records => records[side].view.actions.find(a => a.kind === 'continue').key
      return { ts: m.head, rust: rust.corp.step, side, oldReference: pass(ts), oldKey: pass(rust) }
    }
    async function rewind(side, target) {
      const other = rival(side)
      await store.requestRewind(m, side, target.ts)
      await peers[side].send('rewind', { ...stamp(rust[side]), to: target.rust })
      const vote = await watch(peers[other])
      assert.equal(!!vote.rewind, !!m.rewind)
      if (m.rewind) {
        await store.answerRewind(m, other, m.rewind.proposal, true)
        await peers[other].send('answer', { ...stamp(vote), proposal: vote.rewind.proposal, agree: true })
      }
      await check('accepted rewind')
      assert.equal(rust.corp.step, target.rust)
      coverage.rewind++
      // Even with a fresh revision stamp, the signed pass from the old
      // branch cannot release an answer or consume priority on the fork.
      assert.equal(target.side, side)
      await assert.rejects(store.move(m, side, target.oldReference))
      await assert.rejects(peers[side].send('move', { ...stamp(rust[side]), key: target.oldKey }))
      await check('rejected stale pass')
      assert.equal(rust.corp.step, target.rust)
      coverage.stale++
    }
    await check('opening')
    await sequence('keep', 'keep')
    await play({ move, act, sequence, reconnect, bookmark, rewind, view: side => rust[side].view })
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
  close(peers)
  for (const [key, count] of Object.entries(coverage)) assert.ok(count > 0, 'Missing timing coverage for ' + key)
  console.log('Smart timing comparisons', coverage)
  assert.deepEqual(mismatches, [])
})

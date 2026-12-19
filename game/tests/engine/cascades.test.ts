import test from 'node:test'
import assert from 'node:assert/strict'
import type { Match } from '../../engine.ts'
import { eventByNumber } from '../../engine/eventWindow.ts'
import { captionCause } from '../../engine/recordedLinks.ts'
import { exercise, fixture, identity, install, live, pass, pick, run, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function faceIce(g: Match) {
  g.active = 'runner'
  start(g)
  const a = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
  g.apply('runner', a.key)
}

function result(g: Match) {
  const cascades = g.project('runner').cascades!
  assert.deepEqual(cascades, g.project('corp').cascades)
  assert.ok(cascades?.length)
  return cascades.at(-1)!
}

test('Each Winchester trace belongs to its own firing row after restoring between bids', () => {
  let g = fixture(true)
  const ice = live(g, 'winchester', 'hq')
  g.lookAtTop('corp', g.corp.deck.slice(0, 1))
  g.active = 'runner'
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  step(g, 'continue')
  for (const base of [4, 3, 3]) {
    assert.equal(g.project('corp').traceBid?.base, base)
    const before = g.frame()
    step(g, 'choice')
    g = reopen(g)
    step(g, 'choice')
    for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const view = g.project(seat)
      const trace = view.events!.findLast(e => e.kind === 'trace')!
      assert.equal(trace.uid, ice.uid)
      const row = before[seat]!.cascades!.at(-1)!
      assert.equal(row.action?.kind, 'subroutine')
      assert.deepEqual(trace.action, row.action)
      assert.deepEqual(trace.cause, { kind: 'event', event: row.event })
      assert.deepEqual(eventByNumber(view, row.event)!.action, row.action)
      assert.deepEqual(captionCause(view, trace.at), { kind: 'entry', at: row.owner })
    }
  }
})

test('Whitespace resolves in order and reports the capped loss even when GameNET gains credits', () => {
  for (const pool of [1, 10]) {
    const g = fixture()
    identity(g, 'gamenet_where_dreams_are_real')
    const ice = live(g, 'whitespace', 'rd')
    g.runner.credits = pool
    faceIce(g)
    step(g, 'continue')
    const cascade = result(g)
    assert.equal(cascade.complete, true)
    assert.deepEqual(cascade.ice, { id: ice.id, uid: ice.uid })
    assert.deepEqual(cascade.rows.map(r => r.effects), [
      [{ kind: 'credits', side: 'runner', before: pool, after: Math.max(0, pool - 3) }],
      pool === 1 ? [{ kind: 'endRun' }] : undefined,
    ])
    assert.equal(g.corp.credits, 6)
    if (pool === 1) {
      assert.equal(g.run, undefined)
      step(g, 'credit')
      assert.equal(g.project('runner').cascades, undefined)
    }
  }
})

test('Pharos distinguishes an unbroken end-the-run row from a broken or skipped duplicate', () => {
  for (const breakOne of [true, false]) {
    const g = fixture()
    live(g, 'pharos', 'rd')
    install(g, 'cleaver')
    g.runner.credits = 12
    faceIce(g)
    if (breakOne) {
      const action = g.project('runner').actions.find(a => a.breakQuote)!
      g.apply('runner', action.key, { breakPlan: { ice: action.breakQuote!.ice, subs: [1] } })
    }
    step(g, 'continue')
    const rows = result(g).rows
    assert.deepEqual(rows.map(r => r.status), breakOne
      ? ['fired', 'broken', 'fired']
      : ['fired', 'fired', 'skipped'])
    assert.deepEqual(rows[0].effects, [{ kind: 'tags', side: 'runner', before: 0, after: 1 }])
    assert.deepEqual(rows[breakOne ? 2 : 1].effects, [{ kind: 'endRun' }])
  }
})

test('Prāna Condenser interrupts Tithe without reporting prevented damage or its own payout as ice', () => {
  const g = fixture()
  live(g, 'prana_condenser')
  live(g, 'tithe', 'rd')
  faceIce(g)
  step(g, 'continue')
  const waiting = result(g)
  assert.equal(waiting.complete, false)
  assert.deepEqual(waiting.rows.map(r => r.status), ['resolving', 'live'])
  assert.equal(waiting.rows[0].effects, undefined)
  const yes = g.project('corp').actions.find(a => a.answer)!
  g.apply('corp', yes.key)
  const done = result(g)
  assert.equal(done.seq, waiting.seq)
  assert.equal(done.complete, true)
  assert.deepEqual(done.rows.map(r => r.effects), [
    undefined, [{ kind: 'credits', side: 'corp', before: 8, after: 9 }],
  ])
  assert.deepEqual(done.rows.map(r => r.prevented), [
    [{ kind: 'damage', source: 'prana_condenser', amount: 1, type: 'net' }], undefined,
  ])
  assert.equal(waiting.rows[0].prevented, undefined)
  assert.equal(waiting.rows[0].status, 'resolving')
  const v = g.project('runner')
  assert(!v.events!.some(e => e.kind === 'damage'))
  assert.deepEqual(v.logMessages!.findLast(line => line.kind === 'damage')!.cause,
    { kind: 'entry', at: waiting.owner })
})

test('Bankhar replaces the printed instruction and lethal damage closes the cascade without exposing the grip', () => {
  const g = fixture()
  live(g, 'pharos', 'rd')
  const bankhar = install(g, 'tsakhia_bankhar_gantulga')
  g.active = 'runner'
  exercise(g.emit('turnStart'), d => pick(d, 'R&D'))
  g.runner.hand.length = 0
  run(g)
  const ice = g.servers.find(s => s.id === 'rd')!.ice[0]
  assert.throws(() => exercise(g.encounterIce(ice), pass))
  assert.equal(g.reason, 'Flatline')
  const cascade = result(g)
  assert.equal(cascade.complete, true)
  assert.deepEqual(cascade.rows.map(r => r.status), ['fired', 'skipped', 'skipped'])
  const fired = g.moveOutcomes.findLast(e => e.kind === 'run' && e.replacedBy)
  assert(fired?.kind === 'run' && fired.replacedBy?.uid === bankhar.uid)
  assert.equal(fired.action?.uid, ice.uid)
  assert.deepEqual(g.project('runner').resultAction, fired.action)
  assert.match(cascade.rows[0].label, /Bankhar/)
  assert.deepEqual(cascade.rows[0].effects, [{ kind: 'damage', type: 'net', amount: 1 }])
})

test('Mycoweb firing another ice keeps its effects separate and cannot end a nonexistent run', () => {
  const g = fixture()
  const ice = live(g, 'mycoweb', 'rd')
  const sentry = live(g, 'tithe', 'hq')
  const gate = live(g, 'whitespace', 'archives')
  exercise(g.encounterIce(ice), d => d.prompt === 'Choose a subroutine'
    ? 1 : pick(d, sentry, gate, 'Decline', /^Resolve remaining/))
  const cascades = g.project('runner').cascades!
  assert.deepEqual(cascades.map(c => c.ice.uid), [sentry.uid, gate.uid, ice.uid])
  assert.equal(new Set(cascades.map(c => c.seq)).size, 3)
  assert.ok(cascades[0].standalone)
  assert.deepEqual(cascades[0].rows[0].effects, [{ kind: 'credits', side: 'corp', before: 5, after: 6 }])
  assert.equal(cascades[1].rows[0].effects, undefined)
  assert.ok(cascades[2].rows.every(row => !row.effects))
})

test('Lucky Charm prevents the first end-the-run effect but cannot prevent the next one', () => {
  const g = fixture()
  live(g, 'pharos', 'rd')
  install(g, 'lucky_charm')
  faceIce(g)
  g.flags['success:hq'] = 1
  step(g, 'continue')
  const pending = result(g)
  assert.equal(pending.rows[1].status, 'resolving')
  assert.equal(pending.rows[1].effects, undefined)
  g.apply('runner', g.project('runner').actions.find(a => a.answer)!.key)
  const rows = result(g).rows
  assert.equal(rows[1].status, 'fired')
  assert.equal(rows[1].effects, undefined)
  assert.deepEqual(rows[1].prevented, [{ kind: 'endRun', source: 'lucky_charm' }])
  assert.equal(pending.rows[1].prevented, undefined)
  assert.equal(rows[2].prevented, undefined)
  assert.deepEqual(rows[2].effects, [{ kind: 'endRun' }])
})

test('AirbladeX reduces a Karunā hit without preventing the subsequent jack-out', () => {
  const g = fixture()
  live(g, 'karuna', 'rd')
  install(g, 'airbladex_jsrf_ed')
  faceIce(g)
  step(g, 'continue')
  g.apply('runner', g.project('runner').actions.find(a => a.mode === 1)!.key)
  const pending = result(g)
  g.apply('runner', g.project('runner').actions.find(a => a.answer)!.key)
  const [hit, skipped] = result(g).rows
  assert.deepEqual(hit.prevented, [{ kind: 'damage', source: 'airbladex_jsrf_ed', amount: 1, type: 'net' }])
  assert.deepEqual(hit.effects, [{ kind: 'damage', type: 'net', amount: 1 }, { kind: 'endRun' }])
  assert.deepEqual(pending.rows[0].effects, [hit.effects![0]])
  assert.equal(skipped.prevented, undefined)
})

test('Karunā reports damage before the jack-out decision, then skips the next hit', () => {
  const g = fixture()
  live(g, 'karuna', 'rd')
  faceIce(g)
  step(g, 'continue')
  const pending = result(g)
  const hit = { kind: 'damage', type: 'net', amount: 2 }
  assert.equal(pending.rows[0].status, 'resolving')
  assert.deepEqual(pending.rows[0].effects, [hit])
  g.apply('runner', g.project('runner').actions.find(a => a.answer)!.key)
  const done = result(g)
  assert.equal(done.seq, pending.seq)
  assert.deepEqual(done.rows[0].effects, [hit, { kind: 'endRun' }])
  assert.equal(done.rows[1].status, 'skipped')
  assert.deepEqual(pending.rows[0].effects, [hit])
})

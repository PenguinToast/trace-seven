import test from 'node:test'
import assert from 'node:assert/strict'
import {
  fixture,
  agenda,
  install,
  live,
  add,
  exercise,
  pass,
  idx,
  scored,
  start,
  step,
} from '../rulings/corpRulingsHelpers.ts'
import type { Decision } from '../../engine/api.ts'
import { hasPurgeEffect } from '../../engine/purge.ts'

function corpWindows(g: ReturnType<typeof fixture>, site: string, choose = pass) {
  g.active = 'runner'
  const decisions: Decision[] = []
  exercise(g.makeRun(site), (d) => {
    if (d.side === 'corp' && d.window) decisions.push(d)
    return choose(d)
  })
  return decisions.map((d) => d.window)
}

test('Smart offers Spin Doctor to rescue Archives before breach, without interrupting unrelated runs', () => {
  const g = fixture()
  const spin = live(g, 'spin_doctor')
  const agenda = add(g, 'offworld_office', 'discard')
  live(g, 'rime', 'archives')
  live(g, 'rime', 'archives')
  assert.deepEqual(corpWindows(g, 'hq'), [])
  assert.deepEqual(
    corpWindows(g, 'archives', (d) => {
      if (idx(d, spin) >= 0) return idx(d, spin)
      if (idx(d, agenda) >= 0) return idx(d, agenda)
      return pass(d)
    }),
    ['approach-server'],
  )
  assert.equal(agenda.zone, 'deck')
  assert.equal(spin.zone, 'other')
})

test('Smart never signals Rime or a cross-server rez through the number of Corp windows', () => {
  for (const ice of ['rime', 'palisade']) {
    const g = fixture()
    install(g, 'spin_doctor', 'new')
    install(g, ice, 'archives')
    live(g, 'rime', 'archives')
    assert.deepEqual(corpWindows(g, 'archives'), ['approach-ice'])
  }
})

test('Smart holds Mavirus when there is nothing to purge, including spent Cyberdex Sandbox', () => {
  const g = fixture()
  live(g, 'mavirus', 'rd')
  const sandbox = scored(g, 'cyberdex_sandbox')
  sandbox.marks.used = g.serial
  assert.deepEqual(corpWindows(g, 'archives'), [])
  // A purge can be useful even with no virus counters.
  delete sandbox.marks.used
  assert.deepEqual(corpWindows(g, 'archives'), ['approach-server'])
})

test('An empty basic purge is legal and spends three clicks, even with a zero-counter virus installed', () => {
  const g = fixture()
  const sandbox = agenda(g, 'cyberdex_sandbox')
  install(g, 'conduit').counters.virus = 0
  start(g)
  const purge = g.project('corp').actions.find(a => a.kind === 'purge')
  assert.ok(purge?.emptyPurge)
  g.apply('corp', purge.key)
  assert.equal(g.corp.clicks, 0)
  assert.equal(g.flags.purges, 1)
  // Even an empty purge used up the first purge of the turn.
  step(g, 'score', sandbox)
  const [accept, decline] = g.project('corp').actions
  assert.ok(accept.answer && accept.emptyPurge)
  assert.ok(!decline.answer && !decline.emptyPurge)
  const credits = g.corp.credits
  g.apply('corp', accept.key)
  assert.equal(g.corp.credits, credits)
  assert.equal(g.flags.purges, 2)
})

test('A basic purge clears counters on either side, including unrezzed ice', () => {
  for (const side of ['corp', 'runner']) {
    const g = fixture()
    const infected = side === 'corp' ? install(g, 'palisade', 'hq') : install(g, 'conduit')
    infected.counters.virus = 2
    start(g)
    const purge = g.project('corp').actions.find(a => a.kind === 'purge')
    assert.ok(purge && !purge.emptyPurge)
    g.apply('corp', purge.key)
    assert.equal(infected.counters.virus ?? 0, 0)
    for (const seat of ['corp', 'runner'] as const) {
      const result = g.project(seat).events?.find(e => e.kind === 'purge')
      assert.deepEqual(result?.removed, [{ uid: infected.uid, amount: 2 }])
    }
  }
})

test('Zero-counter purges still pay Sandbox and trash a hosted Physarum Entangler', () => {
  for (const id of ['cyberdex_sandbox', 'physarum_entangler']) {
    const g = fixture()
    live(g, 'karuna', 'hq')
    const p = id === 'cyberdex_sandbox' ? scored(g, id) : install(g, id)
    start(g)
    const credits = g.corp.credits
    const purge = g.project('corp').actions.find(a => a.kind === 'purge')
    assert.ok(purge && !purge.emptyPurge)
    g.apply('corp', purge.key)
    if (id === 'cyberdex_sandbox') assert.equal(g.corp.credits, credits + 4)
    else assert.equal(p.zone, 'discard')
    assert.deepEqual(g.project('runner').events?.find(e => e.kind === 'purge')?.removed, [])
    assert.equal(hasPurgeEffect(g), false)
  }
})

test('Declining B-1001 waits for a new tag or the last chance to end the run', () => {
  const g = fixture()
  const b = live(g, 'b_1001')
  const ping = install(g, 'ping', 'rd')
  live(g, 'rime', 'rd')
  g.corp.credits = 20
  g.runner.tags = 1
  assert.deepEqual(
    corpWindows(g, 'rd', (d) => {
      if (idx(d, ping) >= 0 && d.options[idx(d, ping)].kind === 'rez') return idx(d, ping)
      if (g.runner.tags === 2 && idx(d, b) >= 0) return idx(d, b)
      return pass(d)
    }),
    ['initiation', 'approach-ice', 'approach-ice'],
  )
  assert.equal(g.runner.tags, 1)
  assert.ok(!g.flags.success)
  assert.deepEqual(corpWindows(g, 'archives'), ['initiation', 'approach-server'])
})

test('Declining False Lead at turn start still offers the chance to take the last two clicks', () => {
  const g = fixture()
  const lead = scored(g, 'false_lead')
  start(g)
  while (g.active === 'corp') {
    const v = g.project('corp')
    const choice = v.phase === 'action' ? (g.corp.clicks ? 'credit' : 'end-turn') : v.actions[0].kind
    step(g, choice)
  }
  assert.equal(g.project('corp').window, 'start-window')
  step(g, 'continue')
  step(g, 'credit')
  step(g, 'credit')
  assert.equal(g.project('corp').window, 'response')
  step(g, 'ability', lead)
  assert.equal(g.runner.clicks, 0)
})

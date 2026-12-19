import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, install, live, pass, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import type { Decision } from '../../engine/api.ts'
import { captionCause } from '../../engine/recordedLinks.ts'
import type { View } from '../../types.ts'

const starts = (v: View) => v.events?.flatMap(e => e.kind === 'run' && e.start ? [e.start] : []) ?? []
const redirects = (v: View) => v.events?.flatMap(e => e.kind === 'run' && e.redirect ? [e.redirect] : []) ?? []
const replacements = (v: View) => v.events?.flatMap(e => e.kind === 'run' && e.replacement ? [e.replacement] : []) ?? []
const outcomes = (v: View) => v.events?.flatMap(e =>
  (e.kind === 'run' || e.kind === 'successfulRun') && e.outcome ? [e.outcome] : []) ?? []

test('Lucky Charm either lets Palisade end the run or gives the Runner a chance to jack out past it', () => {
  for (const prevent of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    install(g, 'whitespace', 'rd')
    const ice = live(g, 'palisade', 'rd')
    const charm = install(g, 'lucky_charm')
    g.flags['success:hq'] = 1
    exercise(g.makeRun('rd'), d => {
      if (d.focus === charm) {
        assert.deepEqual(outcomes(g.project('runner')), [])
        return d.options.findIndex(a => a.answer === prevent)
      }
      return d.options.some(o => o.kind === 'jack-out') ? pick(d, 'Jack out') : pass(d)
    })
    for (const seat of ['corp', 'runner'] as const) {
      const v = g.project(seat)
      const stop = v.events!.find(e => e.kind === 'run' && e.outcome)!
      assert.deepEqual(captionCause(v, stop.at), prevent
        ? { kind: 'rule', rule: 'jack-out' } : { kind: 'entry', at: v.cascades![0].owner })
      const fired = v.events!.find(e => e.action?.kind === 'subroutine' && e.action.uid === ice.uid)
      assert.ok(fired?.action)
      assert.deepEqual(stop.action, prevent ? undefined : fired.action)
      assert.deepEqual(outcomes(v), [prevent
        ? { kind: 'jack', server: 'rd', iceAhead: 1 }
        : { kind: 'ice', server: 'rd', iceAhead: 2, sourceId: ice.id, sourceUid: ice.uid }])
    }
  }
})

test('Capybara sees the bypass before movement and either answer passes the same ice once', () => {
  for (const derez of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    const ice = live(g, 'palisade', 'hq')
    install(g, 'malandragem')
    const cap = install(g, 'capybara')
    const stops: number[] = []
    exercise(g.makeRun('hq'), d => {
      const reaction = d.focus === cap
      if (reaction || d.options.some(a => a.kind === 'jack-out')) {
        const step = g.project('runner').run!.traversal
        assert.deepEqual(step, g.project('corp').run!.traversal)
        assert.deepEqual(step, reaction ? { iceAhead: 1, reached: false } :
          { iceAhead: 0, reached: false, bypassed: ice.uid })
        stops.push(step.iceAhead)
        if (reaction) return d.options.findIndex(a => a.answer === derez)
        return pick(d, 'Jack out')
      }
      return pick(d, 'Spend 1 power counter', 'Pass priority')
    })
    assert.deepEqual(stops, [1, 0])
    assert.equal(ice.rezzed, !derez)
    for (const seat of ['runner', 'corp'] as const) {
      const view = g.project(seat)
      assert.equal(view.events!.filter(e => e.kind === 'run' && e.bypass).length, 1)
      assert.ok(view.log.includes('Bypassed Palisade · Malandragem · 1 power counter'))
    }
  }
})

test('An upgrade stopping the run is distinct from the ice the Runner passed', () => {
  const g = fixture()
  g.active = 'runner'
  install(g, 'palisade', 'hq')
  const upgrade = live(g, 'manegarm_skunkworks', 'hq')
  exercise(g.makeRun('hq'), pass)
  assert.deepEqual(outcomes(g.project('runner')), [
    { kind: 'stop', server: 'hq', iceAhead: 0, sourceId: upgrade.id, sourceUid: upgrade.uid },
  ])
})

test('A hidden source cannot be identified by a run outcome, even as ice', () => {
  const g = fixture()
  const hidden = install(g, 'palisade', 'rd')
  run(g)
  exercise(g.controlled('corp', function* () { g.endRun() }, hidden))
  assert.deepEqual(outcomes(g.project('runner')), [{ kind: 'stop', server: 'rd', iceAhead: 1 }])
  assert.ok(!g.project('runner').log.some(line => line.includes(hidden.card.title)))
})

test('A forced encounter names the public ice without disclosing a hidden cause', () => {
  const g = fixture(true)
  const ice = live(g, 'palisade', 'rd')
  const hidden = add(g, 'hedge_fund', 'deck')
  exercise(g.controlled('corp', () => g.encounterIce(ice), hidden), pass)
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = g.project(seat)
    assert.ok(view.log.includes('Encounter Palisade'))
    assert.ok(!JSON.stringify(view.logMessages).includes(hidden.id))
  }
})

test('Conduit only starts a run after accepting the Cold Site Server cost', () => {
  const g = fixture()
  g.active = 'runner'
  g.runner.clicks = 4
  const conduit = install(g, 'conduit')
  live(g, 'cold_site_server', 'rd').counters.power = 1
  use(g, conduit, pass)
  assert.deepEqual(starts(g.project('runner')), [])
  use(g, conduit, d => g.run ? pass(d) : pick(d, 'Yes'))
  for (const seat of ['corp', 'runner'] as const) {
    assert.deepEqual(starts(g.project(seat)), [{ server: 'rd', sourceUid: conduit.uid, sourceId: conduit.id }])
  }
})

test('Basic R&D runs build Conduit counters, but only its click ability accesses extra cards', () => {
  const g = fixture()
  g.active = 'runner'
  g.runner.clicks = 4
  const conduit = install(g, 'conduit')
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund', 'deck')
  const top = g.corp.deck.slice(0, 3).map(p => p.uid)
  const breaches: string[][] = []
  let seen: string[] = []
  const choose = (d: Decision) => {
    if (d.phase === 'access') seen.push(d.focus!.uid)
    if (d.focus !== conduit) return pass(d)
    assert.equal(g.run?.phase, 'run-end')
    breaches.push(seen)
    seen = []
    // Accept both basic-run counters. Decline the third to check that using them costs none.
    return d.options.findIndex(o => o.answer === (breaches.length <= 2))
  }
  exercise(g.makeRun('rd'), choose)
  assert.equal(conduit.counters.virus, 1)
  exercise(g.makeRun('rd'), choose)
  assert.equal(conduit.counters.virus, 2)
  use(g, conduit, choose)
  assert.deepEqual(breaches, [[top[0]], [top[0]], top])
  assert.equal(conduit.counters.virus, 2)
  assert.deepEqual(g.project('runner').log.filter(row => row.includes('extra access')), [
    'Runner gains 2 extra accesses · Conduit',
  ])
})

test('A played run event is public, but a source in a hidden zone exposes neither title nor handle', () => {
  const g = fixture()
  g.active = 'runner'
  const event = add(g, 'tread_lightly')
  exercise(g.operation(event, 0), d => pick(d, 'Archives'))
  const publicUid = event.uid
  g.move(event, 'hand')
  exercise(g.makeRun('archives', event), pass)
  for (const seat of ['corp', 'runner'] as const) {
    const v = g.project(seat)
    const concealed = v.events!.findLast(e => e.kind === 'run' && e.start)!
    assert.equal(concealed.action, undefined)
    assert.deepEqual(captionCause(v, concealed.at), seat === 'corp' ? { kind: 'hidden' } : { kind: 'card', id: event.id })
    assert.deepEqual(starts(v), [
      { server: 'archives', sourceUid: publicUid, sourceId: event.id },
      { server: 'archives' },
    ])
  }
})

test('Proprionegation can send the Runner back outside the ice on the same server', () => {
  const g = fixture(true)
  g.active = 'runner'
  const ice = install(g, 'palisade', 'archives')
  const redirect = scored(g, 'proprionegation', 1)
  let approaches = 0, redirected = false
  exercise(g.makeRun('archives'), d => {
    if (d.window === 'approach-ice' && g.run?.ice === ice) approaches++
    if (d.window === 'approach-server' && d.options.some(o => o.card === redirect.uid)) {
      assert.equal(redirected, false, 'The one agenda counter must be spent')
      redirected = true
      return pick(d, redirect)
    }
    return pass(d)
  })
  assert.equal(approaches, 2)
  for (const seat of ['runner', 'corp', 'spectator'] as const) {
    const view = g.project(seat)
    assert.deepEqual(starts(view), [{ server: 'archives' }])
    assert.deepEqual(redirects(view), [{ from: 'archives', fromIceAhead: 0, server: 'archives', iceAhead: 1 }])
    assert.ok(view.log.includes('Runner moves to the outermost position of Archives · Proprionegation'))
  }
})

test('Passing ice, encountering it again and redirecting during that encounter preserve the actual run path', () => {
  const g = fixture()
  g.serial = 2
  g.active = 'runner'
  install(g, 'palisade', 'rd')
  const outer = live(g, 'tithe', 'rd')
  install(g, 'whitespace', 'archives')
  install(g, 'whitespace', 'archives')
  add(g, 'offworld_office', 'discard')
  scored(g, 'sisyphus_protocol')
  const redirect = scored(g, 'proprionegation', 1)
  g.manualWindows.runner = true

  const encounters: [string, number][] = []
  const gaps: number[] = []
  let reached = false
  exercise(g.makeRun('rd'), d => {
    const r = g.project('runner').run!
    assert.deepEqual(r.traversal, g.project('corp').run?.traversal)
    assert.ok(r.traversal)
    const { iceAhead } = r.traversal
    if (d.phase === 'access') {
      assert.equal(r.server, 'archives')
      assert.deepEqual(r.traversal, { iceAhead: 0, reached: true })
      assert.deepEqual(outcomes(g.project('runner')), [{ kind: 'success', server: 'archives', iceAhead: 0 }])
      reached = true
    } else assert.equal(r.traversal.reached, false)
    if (d.window === 'encounter-ice' && d.side === 'runner') {
      assert.equal(r.ice, outer.uid)
      encounters.push([r.server, iceAhead])
    }
    if (d.window === 'movement' || d.window === 'inward') gaps.push(iceAhead)
    const use = d.options.findIndex(o => o.mode === 'pay' ||
      (d.window === 'encounter-ice' && o.card === redirect.uid))
    return use >= 0 ? use : Math.max(0, d.options.findIndex(o => o.kind === 'continue'))
  })
  assert.deepEqual(encounters, [['rd', 2], ['rd', 1], ['archives', 2]])
  assert.deepEqual(redirects(g.project('runner')), [{ from: 'rd', fromIceAhead: 1, server: 'archives', iceAhead: 2 }])
  assert.deepEqual(g.project('runner').log.filter(row => /^(Encounter |Run redirected)/.test(row)), [
    'Encounter Tithe', 'Encounter Tithe · Sisyphus Protocol', 'Run redirected to Archives · Proprionegation',
  ])
  assert.deepEqual(gaps, [1, 1, 0])
  assert.ok(reached)
  assert.equal(g.project('runner').run, undefined)
  assert.deepEqual(starts(g.project('runner')), [{ server: 'rd' }])
})

test('Cataloguer replacing a Stargate breach is public only after acceptance, even on its last counter', () => {
  const g = fixture(true)
  g.active = 'runner'
  const cataloguer = install(g, 'cataloguer')
  cataloguer.counters.power = 1
  const gate = install(g, 'stargate')
  start(g)
  step(g, 'ability', gate)
  step(g, 'continue')
  step(g, 'choice', cataloguer)
  const offer = g.frame()
  g.apply('runner', offer.runner.actions.find(a => a.answer === true)!.key)
  assert.equal(cataloguer.zone, 'discard')
  const route = { server: 'rd', source: { id: cataloguer.id, uid: cataloguer.uid } }
  for (const seat of ['corp', 'runner'] as const) {
    assert.equal(offer[seat].run?.replacement, undefined)
    assert.deepEqual(replacements(offer[seat]), [])
    const view = g.project(seat)
    assert.equal(view.runSource?.uid, gate.uid)
    assert.deepEqual(view.run?.replacement, route)
    assert.deepEqual(replacements(view), [route])
    assert.equal(view.accessing, undefined)
  }
})

test('Declining Cataloguer keeps the normal access and its later standalone breach has no replacement', () => {
  const g = fixture(true)
  g.active = 'runner'
  const cataloguer = install(g, 'cataloguer')
  start(g)
  add(g, 'hedge_fund', 'deck')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
  g.apply('runner', g.project('runner').actions.find(a => a.answer === false)!.key)
  const normal = g.frame()
  g.apply('runner', normal.runner.actions.find(a => a.access === 'leave')!.key)
  step(g, 'ability', cataloguer)
  const standalone = g.frame()
  assert.ok(normal.runner.run?.traversal?.reached)
  assert.equal(standalone.runner.run?.traversal, null)
  for (const frame of [normal, standalone]) {
    assert.equal(frame.runner.accessing?.from, 'rd')
    for (const view of [frame.runner, frame.corp]) {
      assert.equal(view.run?.replacement, undefined)
      assert.deepEqual(replacements(view), [])
    }
  }
})

test('A standalone breach or forced encounter outside a run has no traversal', () => {
  const g = fixture()
  const ice = live(g, 'palisade', 'rd')
  g.manualWindows.runner = true
  for (const flow of [g.breach('rd'), g.encounterIce(ice)]) {
    let decisions = 0
    exercise(flow, () => {
      decisions++
      for (const seat of ['corp', 'runner'] as const)
        assert.equal(g.project(seat).run?.traversal, null)
      return 0
    })
    assert.ok(decisions)
    assert.deepEqual(starts(g.project('runner')), [])
    assert.deepEqual(outcomes(g.project('runner')), [])
  }
})

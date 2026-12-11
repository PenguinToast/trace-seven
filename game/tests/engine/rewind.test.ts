import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { heistDeal } from '../../heist/setup.ts'
import { atRaid } from '../heist/finish.ts'
import { add, fixture, identity, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function runnerTurn() {
  const g = fixture()
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.actingSeat === 'corp') step(g, 'select')
  return g
}

function run(g: Match, server: string) {
  const action = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!
  g.apply('runner', action.key)
}

test('Playing from the grip, searching the stack and shuffling unseen cards are safe until a draw', () => {
  const g = runnerTurn()
  const tutor = add(g, 'mutual_favor')
  const event = add(g, 'sure_gamble')
  step(g, 'credit')
  step(g, 'play', event)
  assert.equal(event.zone, 'discard')
  assert.equal(g.frame().reversible, true)
  step(g, 'play', tutor)
  assert.ok(g.project('runner').actions.some(a => a.kind === 'select'))
  assert.equal(g.frame().reversible, true)
  const before = g.runner.deck.map(c => c.uid)
  step(g, 'choice')
  assert.ok(g.runner.deck.every(c => !before.includes(c.uid)))
  assert.equal(g.frame().reversible, true)
  step(g, 'draw')
  assert.equal(g.frame().reversible, false)
})

test('The top card can be disclosed by a private prompt before it moves', () => {
  const g = fixture()
  identity(g, 'nuvem_sa_law_of_the_land')
  const operation = add(g, 'hedge_fund')
  start(g)
  const top = g.corp.deck[0]
  step(g, 'play', operation)
  assert.equal(g.project('corp').focus?.id, top.id)
  assert.equal(g.project('runner').focus, undefined)
  assert.equal(g.frame().reversible, false)
  step(g, 'choice')
  assert.equal(top.zone, 'discard')
  assert.equal(g.frame().reversible, true)
})

test('Approaching any facedown ice is safe. Its rez or a pause that depends on a hidden ability is new information', () => {
  const g = runnerTurn()
  const ice = install(g, 'palisade', 'rd')
  run(g, 'rd')
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.frame().reversible, true)
  step(g, 'rez', ice)
  assert.equal(g.frame().reversible, false)
  step(g, 'continue')
  assert.equal(g.run, undefined)
  assert.equal(g.frame().reversible, true)

  const other = runnerTurn()
  install(other, 'magistrate_revontulet', 'new')
  run(other, 'hq')
  step(other, 'continue')
  assert.equal(other.project('corp').pause?.reason, 'ability')
  assert.equal(other.frame().reversible, false)
})

test('Pause next, Always and a prepared Ask can bluff an off-site rez without giving it away through Undo', () => {
  function approach(id: string, policy: 'smart' | 'hold' | 'always' | 'ask', site = 'new') {
    const g = runnerTurn()
    const root = install(g, id, site)
    // Arm Hold at the jack-out decision after both passes, so the next
    // window is the one where the Corp can rez.
    g.apply('runner', 'stop/movement/pass')
    run(g, 'hq')
    assert.equal(g.project('runner').phase, 'movement')
    if (policy === 'ask') {
      const ask = g.project('corp').prepare!.actions.find(a => a.kind === 'ask')!
      g.applyTiming({ side: 'corp', settings: { prepared: ask.key } })
    }
    if (policy === 'hold') g.applyTiming({ side: 'corp', settings: { holding: true } })
    if (policy === 'always') g.applyTiming({ side: 'corp', settings: { stops: { 'approach-server': 'always' } } })
    step(g, 'continue')
    const { corp, runner, reversible } = g.frame()
    assert.equal(corp.window, 'approach-server')
    assert.equal(corp.actions.some(a => a.kind === 'rez' && a.card === root.uid), id !== 'offworld_office')
    return { runner, reversible }
  }
  const natural = approach('magistrate_revontulet', 'smart')
  assert.equal(natural.reversible, false)
  for (const mode of ['hold', 'always', 'ask'] as const) {
    assert.deepEqual(approach('offworld_office', mode), natural)
    assert.deepEqual(approach('magistrate_revontulet', mode), natural)
    assert.equal(approach('manegarm_skunkworks', mode, 'hq').reversible, true)
  }
})

test('Yagi’s public bluff is reversible. If able protects both a pause and a skip from probing HQ', () => {
  for (const mode of ['smart', 'able']) for (const target of ['palisade', 'hedge_fund']) {
    const g = runnerTurn()
    live(g, 'tithe', 'hq')
    scored(g, 'project_yagi_uda', 1)
    g.corp.hand.length = 0
    add(g, target)
    if (mode === 'able') g.apply('corp', 'stop/approach-ice/able')
    run(g, 'hq')
    assert.equal(g.actingSeat === 'corp', mode === 'smart' || target === 'palisade')
    assert.equal(g.project('runner').pause?.key, undefined)
    assert.equal(g.frame().reversible, mode === 'smart')
  }
})

test('Passing a possible hidden pre-approach rez cannot be probed by a free rewind', () => {
  for (const id of ['mitra_aman', 'manegarm_skunkworks']) {
    const g = runnerTurn()
    g.goal = 7
    const root = install(g, id, 'new')
    install(g, 'palisade', root.server)
    step(g, 'credit')
    run(g, root.server!)
    assert.equal(g.project('corp').window, id === 'mitra_aman' ? 'initiation' : 'approach-ice')
    assert.equal(g.frame().reversible, false)
  }
})

test('Revealing Archives locks the breach only when the cards were facedown', () => {
  for (const faceup of [true, false]) {
    const g = runnerTurn()
    g.corp.discard.length = 0
    const agenda = add(g, 'offworld_office', 'discard')
    agenda.faceup = faceup
    run(g, 'archives')
    step(g, 'continue')
    assert.equal(g.project('runner').accessing?.id, agenda.id)
    assert.equal(g.frame().reversible, faceup)
    step(g, 'choice')
    assert.equal(agenda.zone, 'scored')
    assert.equal(g.frame().reversible, true)
  }
})

test('An empty HQ still gives a new Heist scouting report, then ordinary actions become reversible again', () => {
  const heist = atRaid('docklands_pass', 1, 2, 'exchange')
  const { corp, runner, setup } = heistDeal(heist, 'after-hours')
  const g = new Match('after-hours/exchange', corp, runner, { heist, setup })
  step(g, 'keep')
  while (g.corp.hand.length) g.move(g.corp.hand[0], 'deck')
  run(g, 'hq')
  while (g.actingSeat === 'corp') step(g, 'continue')
  assert.equal(g.frame().reversible, true)
  step(g, 'continue')
  assert.deepEqual(g.project('runner').heist?.scouted, ['hq'])
  assert.equal(g.project('runner').heist?.progress, 0)
  assert.equal(g.frame().reversible, false)
  step(g, 'credit')
  assert.equal(g.frame().reversible, true)
})

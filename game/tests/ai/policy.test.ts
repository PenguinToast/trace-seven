import test from 'node:test'
import assert from 'node:assert/strict'
import { cardAbilities } from '../../engine/actions.ts'
import { fixture, put, rez, add, run, play } from '../rulings/rigCases.ts'
import { choose, type Memory, type Difficulty } from '../../ai.ts'
import type { Side, View } from '../../types.ts'
import type { Match } from '../../engine.ts'
import { context } from '../../ai/context.ts'
import { breaksNeeded, openIce, price } from '../../ai/encounters.ts'
import { playValue } from '../../ai/runner/cards.ts'
import { decisionView, hardPilot } from './pilot.ts'

// Restrict the policy to legal click actions and the deciding seat's projection.
function think(m: Match, side: Side, memory: Memory = {}, level: Difficulty = 'hard') {
  const v = decisionView(m, { side, phase: 'action', options: m['basics'](side) })
  v.active = side
  const key = choose(v, level, { turn: v.turn, ...memory })
  return v.actions.find((a) => a.key === key)!
}
test('Corp keeps a flooded hand until a remote is affordable, even while R&D runs low', () => {
  for (const level of ['easy', 'medium', 'hard'] as const) {
    const m = fixture()
    m.active = 'corp'
    while (m.corp.deck.length > 2) m.corp.deck.pop()
    for (let i = 0; i < 5; i++) add(m, 'offworld_office')
    m.corp.clicks = 2
    m.corp.credits = 5
    assert.notEqual(think(m, 'corp', {}, level).kind, 'play')
    put(m, 'pharos', 'new')
    assert.notEqual(think(m, 'corp', {}, level).kind, 'play')
    m.corp.credits = 11
    assert.equal(think(m, 'corp', {}, level).server, 'remote1')
  }
})
test('Do not reveal a fresh agenda unnecessarily, spend the rez reserve on Pharos, or advance a scorable card', () => {
  const m = fixture()
  m.active = 'corp'
  const wall = put(m, 'pharos', 'new')
  const agenda = put(m, 'offworld_office', 'remote1')
  wall.counters.advancement = 1
  add(m, 'seamless_launch')
  m.corp.credits = 7
  m.corp.clicks = 1
  assert.notEqual(think(m, 'corp').kind, 'advance')
  agenda.counters.advancement = 4
  assert.notEqual(think(m, 'corp').card, agenda.uid)
})
test('Take an immediate two-advance score even without a scoring server', () => {
  const m = fixture()
  m.active = 'corp'
  m.corp.clicks = 3
  const f = add(m, 'greenmail')
  assert.equal(think(m, 'corp').card, f.uid)
  const g = put(m, 'greenmail', 'new')
  m.corp.clicks = 2
  assert.equal(think(m, 'corp').card, g.uid)
})
test('Vulnerability Audit only blocks scoring the copy installed this turn', () => {
  const m = fixture()
  m.active = 'corp'
  m.corp.clicks = 2
  const fresh = put(m, 'vulnerability_audit', 'new')
  fresh.counters.advancement = 2
  assert.notEqual(think(m, 'corp').card, fresh.uid)
  const older = put(m, 'vulnerability_audit', 'new')
  older.installed = m.serial - 2
  older.counters.advancement = 2
  assert.equal(think(m, 'corp').card, older.uid)
})
test('Expert Runner draws before risking lethal damage at an advanced remote', () => {
  const m = fixture()
  const root = put(m, 'urtica_cipher', 'new')
  root.counters.advancement = 2
  for (let i = 0; i < 3; i++) add(m, 'sure_gamble')
  assert.equal(think(m, 'runner').kind, 'draw')
  add(m, 'sure_gamble')
  assert.equal(think(m, 'runner').server, 'remote1')
})
test('Expert Runner installs a temporary breaker and retries a failed run before the Corp scores', () => {
  const m = fixture()
  const target = put(m, 'offworld_office', 'new')
  target.counters.advancement = 1
  rez(m, 'palisade', 'remote1')
  const drill = add(m, 'mayfly')
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  m.runner.clicks = 2
  const memory = { runs: { remote1: 1 } }
  assert.equal(think(m, 'runner', memory).card, drill.uid)
  put(m, 'mayfly')
  m.runner.clicks = 1
  assert.equal(think(m, 'runner', memory).server, 'remote1')
})

test('Spec Work keeps the last breaker of each class and can sell a spare', () => {
  const m = fixture()
  const spec = add(m, 'spec_work')
  put(m, 'num')
  put(m, 'cleaver')
  const value = () => {
    const v = m.project('runner')
    const action = m['basics']('runner').find(a => a.card === spec.uid)!
    return playValue(context(v, 'hard', {}), { ...action, key: 'sell' }, 'spec_work').score
  }
  assert.ok(value() < 0)
  put(m, 'boi_tata')
  assert.ok(value() > 0)
})

test('A remote plan cannot spend more memory than the rig has while counting every installed program', () => {
  const m = fixture('jinteki_restoring_humanity', 'captain_padma_isbister_intrepid_explorer')
  put(m, 'ballista', 'new')
  put(m, 'la_costa_grid', 'remote1')
  put(m, 'orca')
  put(m, 'k2cp_turbine')
  put(m, 'coalescence').counters.power = 1
  m.runner.credits = 9
  m.corp.credits = 6
  for (const id of ['swift', 'overclock', 'sure_gamble', 'sure_gamble']) add(m, id)
  const mayfly = add(m, 'mayfly')
  assert.equal(m.memory(), m.maxMemory())
  assert.equal(think(m, 'runner').server, 'remote1')

  // Adding the program now preserves the engine that funds the breach.
  put(m, 'dzmz_optimizer')
  put(m, 'dzmz_optimizer')
  assert.equal(m.maxMemory() - m.memory(), 2)
  assert.equal(think(m, 'runner').card, mayfly.uid)
})

test('Do not spend the remote reserve on R&D when Tread Lightly raises the quoted rez cost', () => {
  const m = fixture()
  put(m, 'palisade', 'new')
  put(m, 'send_a_message', 'remote1')
  const ice = put(m, 'whitespace', 'rd')
  const attack = run(m, ice)
  m.corp.credits = 6
  function decision() {
    const options = cardAbilities(m, 'corp', { phase: 'approach-ice', rez: true })
    const v = decisionView(m, { side: 'corp', phase: 'approach-ice', options })
    for (const a of v.actions) a.label = 'Activate'
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    const key = choose(v, 'hard', {})
    return v.actions.find((a) => a.key === key)?.kind
  }
  assert.equal(decision(), 'rez')
  attack.source = add(m, 'tread_lightly')
  m.move(attack.source, 'other')
  attack.source.marks.resolving = 1
  assert.equal(decision(), 'continue')
})

// Drive every activation and any nested subroutine picks through the actual
// seat projection. The buttons deliberately reveal nothing about the option.
function encounterWithoutLabels(m: Match) {
  const played: View['actions'] = []
  const memory: Memory = {}
  play(m.encounterIce(m.run!.ice!), d => {
    const v = decisionView(m, d)
    v.prompt = undefined
    for (const a of v.actions) a.label = 'Use'
    for (const server of v.servers)
      for (const ice of server.ice)
        for (const sub of ice.subs ?? []) sub.label = 'Resolve'
    const key = choose(v, 'hard', memory)
    const i = v.actions.findIndex(a => a.key === key)
    played.push(v.actions[i])
    return i
  })
  return played
}

test('An encounter uses the cheapest full break even when the menu omits prices', () => {
  const m = fixture()
  const wall = rez(m, 'palisade', 'new')
  put(m, 'cleaver') // Would pay 2 to boost before breaking.
  const gauss = put(m, 'gauss') // Its turn-of-install bonus matches this remote’s ice.
  const r = run(m, wall)
  const initial = m.runner.credits
  const [action] = encounterWithoutLabels(m)
  assert.equal(action.card, gauss.uid)
  assert.equal(action.creditCost, 1)
  assert.ok(r.subs[0].broken)
  assert.equal(initial - m.runner.credits, 1)
})

test('A partial break stops the run-ending subroutines and leaves Envelopment to trash itself', () => {
  const m = fixture()
  const wall = rez(m, 'envelopment', 'hq')
  put(m, 'cleaver')
  const r = run(m, wall)
  const initial = m.runner.credits
  encounterWithoutLabels(m)
  assert.deepEqual(r.subs.map(s => s.broken), [true, true, true, true, false])
  assert.equal(wall.zone, 'discard')
  assert.equal(r.ended, false)
  assert.equal(initial - m.runner.credits, 6)
})

test('Little Engine costs only two stops and pays the Runner when the last subroutine fires', () => {
  for (const [id, payout] of [['little_engine', 5], ['reboot_little_engine', 4]] as const) {
    const m = fixture()
    const ice = rez(m, id, 'hq')
    put(m, 'gordian_blade')
    const x = context(m.project('runner'), 'hard', {})
    const cost = price(x, x.face(ice.uid)!, x.server('hq')!)
    // Include the case where the Runner can afford a full automatic break.
    m.runner.credits = cost + 1
    const r = run(m, ice)
    encounterWithoutLabels(m)
    assert.deepEqual(r.subs.map(s => s.broken), [true, true, false])
    assert.equal(r.ended, false)
    assert.equal(m.runner.credits, 1 + payout)
  }
})

test('After Banner prevents a plain stop, the Runner saves the additional break cost', () => {
  const m = fixture(), ice = rez(m, 'ice_wall')
  const banner = put(m, 'banner')
  put(m, 'corroder')
  const r = run(m, ice), pilot = hardPilot(m, 'runner')
  play(m.encounterIce(ice), d => {
    const prevent = d.options.findIndex(t => t.card === banner.uid && t.kind === 'ability')
    return prevent >= 0 ? prevent : pilot(d)
  })
  assert.equal(r.ended, false)
  assert.equal(r.subs[0].broken, false)
})

test('An older projection can identify a harmless printed row but never a grant or replacement', () => {
  const m = fixture(), p = rez(m, 'little_engine')
  const ice = context(m.project('runner'), 'hard', {}).face(p.uid)!
  const rows = ice.subs!
  delete rows[2].subEffect
  rows.unshift({ ...rows[2], granted: true })
  assert.equal(breaksNeeded(ice), 3)
  rows[3].subEffect = { end: 'run' }
  assert.equal(breaksNeeded(ice), 4)
  delete rows[3].subEffect
  rows[1].subEffect = { damage: 1 }
  assert.equal(breaksNeeded(ice), 4)
})

test('Spend two clicks on the critical Ansel 2.0 subroutines even after Stick and Poke shifts their indices', () => {
  const m = fixture()
  const ice = rez(m, 'ansel_2_0', 'hq')
  const resource = put(m, 'stick_and_poke')
  add(m, 'sure_gamble')
  m.runner.clicks = 2
  const r = run(m, ice)
  encounterWithoutLabels(m)
  assert.deepEqual(r.subs.map(s => s.broken), [false, true, false, false, true])
  assert.equal(m.runner.clicks, 0)
  assert.equal(resource.zone, 'installed')
  assert.equal(r.ended, false)
})

test('Vicsek threatens one damage per tag only once the Runner can see it', () => {
  const m = fixture()
  const ice = put(m, 'vicsek', 'rd')
  const estimate = () => {
    const x = context(m.project('runner'), 'hard', {})
    const site = x.server('rd')!
    return openIce(x, site.ice[0], site, 0, 0)
  }
  assert.equal(estimate(), undefined)
  play(m.rez(ice, Infinity))
  assert.equal(estimate()?.damage, 0)
  m.runner.tags = 3
  assert.equal(estimate()?.damage, 3)
})

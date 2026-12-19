import assert from 'node:assert/strict'
import test from 'node:test'
import { printedBreak } from '../../engine/breakRequirements.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { registry } from '../../registry.ts'
import { add, exercise, fixture, install, live, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('Atman ignores unrezzed ice. Changing the suggestion does not change the signed choices or force a payment.', () => {
  function installAtman(id: string, rezzed: boolean, expected: number) {
    const g = fixture()
    g.upgradeMenu('atman', 0, 'test')
    g.active = 'runner'
    g.runner.credits = 8
    const atman = add(g, 'atman')
    if (rezzed) live(g, id, 'rd')
    else install(g, id, 'rd')
    start(g)
    step(g, 'play', atman)
    const actions = g.project('runner').actions
    assert.deepEqual(actions.filter(a => a.amountOffer?.preferred).map(a => a.mode), [expected])
    assert.deepEqual(actions.map(a => a.mode), [0, 1, 2, 3, 4, 5])
    g.apply('runner', actions[2].key)
    assert.equal(g.strength(atman), 2)
    assert.equal(g.runner.credits, 3)
    return actions.map(a => a.key)
  }
  const hidden = installAtman('ice_wall', false, 4)
  assert.deepEqual(hidden, installAtman('wall_of_static', false, 4))
  assert.deepEqual(hidden, installAtman('ice_wall', true, 1))
})

test('Atman matches advanced ice now, or the most common affordable strength outside the encounter', () => {
  for (const [encounter, credits, expected] of [[true, 6, 5], [false, 6, 3], [true, 4, 3], [false, 2, 2]] as const) {
    const g = fixture()
    const ice = live(g, 'ice_wall', 'rd')
    ice.counters.advancement = 4
    live(g, 'wall_of_static', 'hq')
    live(g, 'architect', 'archives')
    live(g, 'turing', 'hq') // Strength 2, immune to AI breakers.
    if (encounter) {
      const r = run(g)
      r.ice = ice
      r.subs = g.subs(ice).map(s => new EncounterRow(s))
    }
    const atman = add(g, 'atman')
    g.runner.credits = credits
    exercise(g.install(atman, undefined, Infinity), d => d.options.findIndex(a => a.amountOffer?.preferred))
    assert.equal(g.runner.credits, credits - expected)
    assert.equal(g.strength(atman), expected)
    if (expected === 5) assert.equal(printedBreak(g, atman, registry.atman.breaker!, 'encounter-ice')!.reason, undefined)
  }
})

test('Draco buys just enough strength to stop Mimic, ignoring facedown programs and incompatible breakers', () => {
  for (const shown of [true, false]) {
    const g = fixture()
    const mimic = install(g, 'mimic')
    if (!shown) mimic.faceup = false
    install(g, 'yog_0')
    const ice = install(g, 'draco', 'rd')
    g.corp.credits = 6
    exercise(g.rez(ice), d => d.options.findIndex(a => a.amountOffer?.preferred))
    assert.equal(g.strength(ice), shown ? 4 : 0)
    assert.equal(g.corp.credits, 6 - ice.card.cost! - (shown ? 4 : 0))
    if (shown) {
      const r = run(g)
      r.ice = ice
      r.subs = g.subs(ice).map(s => new EncounterRow(s))
      assert.ok(printedBreak(g, mimic, registry.mimic.breaker!, r.phase)!.reason)
    }
  }
})

test('Corporate Troubleshooter boosts the chosen ice above Corroder without enabling an exact Atman match', () => {
  const g = fixture()
  const wall = live(g, 'ice_wall', 'rd'), other = live(g, 'ice_wall', 'rd')
  const boost = live(g, 'corporate_troubleshooter', 'rd')
  const corroder = install(g, 'corroder'), atman = add(g, 'atman')
  exercise(g.install(atman, undefined, Infinity), () => 3)
  const credits = g.corp.credits
  use(g, boost, d => {
    const preferred = d.options.findIndex(a => a.amountOffer?.preferred)
    return preferred >= 0 ? preferred : pick(d, wall)
  })
  assert.equal(boost.zone, 'discard')
  assert.equal(g.corp.credits, credits - 3)
  assert.equal(g.strength(wall), 4)
  assert.ok(g.strength(wall) > g.strength(corroder))
  assert.notEqual(g.strength(wall), g.strength(atman))
  assert.equal(g.strength(other), 1)
})

test('Mammon reserves pump credits and buys expiring counters only for reachable rezzed ice', () => {
  for (const [hive, credits, power] of [[true, 9, 5], [true, 8, 1], [false, 9, 0]] as const) {
    const g = fixture()
    const mammon = install(g, 'mammon')
    if (hive) {
      live(g, 'hive', 'rd')
      live(g, 'ice_wall', 'hq')
    } else install(g, 'hive', 'rd')
    live(g, 'swordsman', 'archives')
    g.runner.credits = credits
    exercise(registry.mammon.on!.turnStart(g, mammon), d => d.options.findIndex(a => a.amountOffer?.preferred))
    assert.equal(mammon.counters.power ?? 0, power)
    assert.equal(g.runner.credits, credits - power)
    exercise(registry.mammon.on!.turnEnd(g, mammon))
    assert.ok(!mammon.counters.power)
  }
})

test('An encounter with Swordsman cannot set the recommended strength of an AI breaker', () => {
  const g = fixture()
  const ice = live(g, 'swordsman', 'rd')
  live(g, 'ice_wall', 'hq')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  const atman = add(g, 'atman')
  exercise(g.install(atman, undefined, Infinity), d => d.options.findIndex(a => a.amountOffer?.preferred))
  assert.equal(g.strength(atman), 1)
})

test('Fawkes suggests enough strength for Architect and Paperclip covers the unbroken rows on Hive', () => {
  for (const combined of [false, true]) {
    const g = fixture()
    const ice = live(g, combined ? 'hive' : 'architect', 'rd')
    const p = install(g, combined ? 'paperclip' : 'fawkes')
    if (!combined) install(g, 'mantle')
    const r = run(g)
    r.ice = ice
    r.subs = g.subs(ice).map(s => new EncounterRow(s))
    if (combined) r.subs[0].broken = true
    const pump = registry[p.id].abilities!(g, p, 'runner', r.phase)[0]
    const before = g.strength(p)
    exercise(pump.exec!(), d => Math.max(0, d.options.findIndex(a => a.amountOffer?.preferred)))
    assert.equal(g.strength(p) - before, combined ? 4 : 2)
    if (combined) assert.ok(r.subs.every(s => s.broken))
    else assert.equal(printedBreak(g, p, registry[p.id].breaker!, r.phase)!.reason, undefined)
  }
})

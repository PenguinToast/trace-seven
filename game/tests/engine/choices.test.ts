import test from 'node:test'
import assert from 'node:assert/strict'
import { semanticIds } from '../../engine/choices.ts'
import { joinMessages, labeled, msg } from '../../engine/messages.ts'
import { choiceValue, promptFields, type Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import {
  add,
  agenda,
  exercise,
  fixture,
  install,
  live,
  pass,
  run,
  start,
  step,
} from '../rulings/corpRulingsHelpers.ts'

function identities(d: Decision) {
  const ids = semanticIds(d)
  const options = d.options.map((o) => ({ ...o, label: 'New wording' })).reverse()
  assert.deepEqual(semanticIds({ ...d, options, ...promptFields(msg('Other wording')) }), ids.toReversed())
  return ids
}

test('A queued install tolerates reordered fields but cancels if its price changes', () => {
  const g = fixture(true)
  g.corp.credits = 10
  install(g, 'nico_campaign', 'new')
  const asset = add(g, 'nico_campaign')
  g.apply('corp', 'windows')
  step(g, 'keep')
  step(g, 'keep')
  step(g, 'continue')
  const next = g.project('corp').nextActions!.find(a => a.card === asset.uid && a.serverInstall)!
  const quote = g.validateNextClick('corp', next.key, {})
  // Accept an older quote only if the server already queued it.
  const legacy = 'PXzIHvfxNVsGjatqsvS5XSsa6q_M2TvfGGWouFdISrY'
  assert.throws(() => g.validateNextClick('corp', next.key.slice(0, next.key.indexOf('.') + 1) + legacy, {}), /offer changed/)
  step(g, 'continue')
  const action = g['current'].options.find(a => a.card === asset.uid && a.serverInstall)!
  const key = g.afterClickPass('corp', quote, {})
  assert.ok(key)
  assert.equal(g.afterClickPass('corp', legacy, {}), key)
  const { server, zone, minimum, cost, required } = action.serverInstall!
  action.serverInstall = { zone, server, minimum, cost, required }
  assert.equal(g.afterClickPass('corp', quote, {}), key)
  action.serverInstall.cost = cost! + 1
  assert.equal(g.afterClickPass('corp', quote, {}), undefined)
  assert.equal(g.afterClickPass('corp', legacy, {}), undefined)
})

test('Replaying No Free Lunch distinguishes removing a tag from gaining credits', () => {
  const g = fixture()
  const p = install(g, 'no_free_lunch')
  const menu = (): Decision => ({
    side: 'runner',
    phase: 'action',
    options: registry[p.id].abilities!(g, p, 'runner', 'action'),
  })
  const [gain] = identities(menu())
  g.runner.tags = 1
  const d = menu()
  const [gainAgain, untag] = identities(d)
  assert.equal(gainAgain, gain)
  assert.ok(untag && untag !== gain)
  // Missing rule identities must never cause a fallback to the visible text.
  const options = d.options.map(({ [choiceValue]: _, ...o }) => o)
  assert.throws(() => semanticIds({ ...d, options }), /Ambiguous/)
})

test('Brân’s identical end-the-run subroutines keep their identities after another subroutine breaks', () => {
  const g = fixture()
  const breaker = install(g, 'cleaver')
  const ice = live(g, 'bran_1_0', 'rd')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map((s) => ({ ...s, broken: false, fired: false, native: true }))
  let selected: string | undefined
  exercise(g.breakSubs(breaker, 2), (d) => {
    const ids = identities(d)
    if (!selected) {
      assert.equal(d.options[1].label, d.options[2].label)
      assert.deepEqual(d.options.map((a) => a.subIndex), [0, 1, 2])
      selected = ids[2]
      return 0
    }
    assert.equal(ids.indexOf(selected), 1)
    assert.equal(d.options[1].subIndex, 2)
    return ids.indexOf(selected)
  })
  assert.deepEqual(r.subs.map((s) => s.broken), [true, false, true])
  const event = g.project('runner').events!.at(-1)!
  assert.ok(event.kind === 'run' && event.break)
  assert.deepEqual(event.break.indices, [0, 2])
})

test('Pressure Spike keeps its normal boost when its Threat 4 boost is used', () => {
  const g = fixture()
  const breaker = install(g, 'pressure_spike')
  live(g, 'palisade', 'rd')
  g.corp.extraPoints = g.corp.points = 4
  g.apply('runner', 'windows')
  const initial = g.strength(breaker)
  const credits = g.runner.credits
  let normal: string | undefined
  let outside = false
  let checked = false
  exercise(g.makeRun('rd'), (d) => {
    if (d.side !== 'runner') return pass(d)
    const pumps = d.options.filter((o) => o.card === breaker.uid && o.dynamic === 'pump')
    if (d.window === 'approach-ice') {
      assert.equal(pumps.length, 2)
      identities(d)
      outside = true
    }
    if (d.window !== 'encounter-ice') return pass(d)
    const ids = identities(d)
    if (!normal) {
      assert.equal(pumps.length, 2)
      const threat = pumps.find((o) => o[choiceValue] === 'threat-pump')!
      normal = ids[d.options.indexOf(pumps.find((o) => o !== threat)!)]
      return d.options.indexOf(threat)
    }
    assert.equal(pumps.length, 1)
    assert.equal(ids[d.options.indexOf(pumps[0])], normal)
    assert.equal(g.strength(breaker), initial + 9)
    assert.equal(g.runner.credits, credits - 2)
    checked = true
    return pass(d)
  })
  assert.ok(outside && checked)
})

test('Yakov pays for each trashed copy and manual timing distinguishes the two triggers', () => {
  for (const manual of [false, true]) {
    const g = fixture()
    const yakov = live(g, 'yakov_erikovich_avdakov')
    const ice = [install(g, 'palisade', yakov.server), install(g, 'palisade', yakov.server)]
    const balance = g.corp.credits
    g.manualWindows.corp = manual
    let ordered = false
    exercise(g.trashMany(ice), (d) => {
      assert.equal(d.options.length, 2)
      assert.equal(d.options[0].label, d.options[1].label)
      identities(d)
      ordered = true
      return 1
    })
    assert.equal(ordered, manual)
    assert.equal(g.corp.credits, balance + 4)
  }
})

test('Vera selects the exact revealed copy without exposing grip UIDs', () => {
  const g = fixture()
  const vera = live(g, 'vera_ivanovna_shuyskaya')
  const scorer = agenda(g, 'offworld_office')
  const first = add(g, 'sure_gamble')
  const second = add(g, 'sure_gamble')
  start(g)
  step(g, 'score', scorer)
  step(g, 'choice', vera)
  step(g, 'choice') // Reveal the grip.
  const menu = g.menu()
  const chosen = menu[g.runner.hand.indexOf(second)]
  assert.ok(chosen)
  const actions = g.project('corp').actions
  assert.ok(actions.every((a) => !a.card && !Object.getOwnPropertySymbols(a).length))
  assert.deepEqual(g.project('runner').actions, [])
  g.apply('corp', actions[g.menu().indexOf(chosen)].key)
  assert.equal(second.zone, 'discard')
  assert.equal(first.zone, 'hand')
})

test('Wage Workers counts the same mining action as its displayed balance changes', t => {
  const g = fixture()
  live(g, 'wage_workers')
  const mine = live(g, 'regolith_mining_license')
  const original = registry[mine.id]
  const offers = original.abilities!
  const quote = (...args: Parameters<typeof offers>) => offers(...args).map(a => ({
    ...a, ...labeled(joinMessages([a.labelMessage, msg('{0} remaining', mine.counters.credit)])),
  }))
  registry[mine.id] = { ...original, abilities: Object.assign(quote, offers) }
  t.after(() => { registry[mine.id] = original })
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'ability', mine)
  assert.equal(mine.counters.credit, 6)
  assert.equal(g.corp.clicks, 1)
  assert.equal(g.flags.distinct, 1)
})

test('An authenticated choice survives a reordered or relabeled menu and binds price, seat, match and branch', () => {
  const g = fixture(true)
  const op = add(g, 'hedge_fund')
  g.upgradeMenu('table-A', 2)
  start(g)
  const offer = () => g.project('corp').actions.find(a => a.kind === 'play' && a.card === op.uid)!
  const { key } = offer()
  assert(!key.includes(op.uid))
  const d = g['current']
  d.options.reverse()
  const action = d.options.find(o => o.card === op.uid && o.kind === 'play')!
  Object.assign(action, labeled(msg('Play')))
  action.secondary = true
  assert.equal(offer().key, key)
  assert.throws(() => g.apply('runner', key), /stale/)
  const original = action.creditCost
  action.creditCost = 3
  assert.throws(() => g.apply('corp', key), /stale/)
  action.creditCost = original
  g.upgradeMenu('table-A', 3)
  assert.throws(() => g.apply('corp', key), /stale/)
  g.upgradeMenu('table-B', 2)
  assert.throws(() => g.apply('corp', key), /stale/)
  g.upgradeMenu('table-A', 2)
  const before = g.corp.credits
  g.apply('corp', key)
  assert.equal(g.corp.credits, before + 4)
  assert.equal(op.zone, 'discard')
  assert.throws(() => g.apply('corp', key), /stale/)
})

test('Salem’s Hospitality authenticates the chosen design and rejects substituted, ineligible and missing names', () => {
  const g = fixture(true)
  const op = add(g, 'salems_hospitality')
  const target = add(g, 'sure_gamble')
  start(g)
  g.apply('corp', g.project('corp').actions.find(a => a.kind === 'play' && a.card === op.uid)!.key)
  const { key } = g.project('corp').actions.find(a => a.id === target.id)!
  assert(key.endsWith('/' + target.id))
  const signature = key.split('/')[0]
  for (const invalid of [signature, signature + '/corroder', signature + '/hedge_fund', signature + '/not_a_card'])
    assert.throws(() => g.apply('corp', invalid), /stale/)
  g['current'].options.reverse()
  // A text-only picker and a tile picker offer exactly the same names.
  delete g['current'].options.find(o => o.id === target.id)!.cardPick
  g.apply('corp', key)
  assert.equal(target.zone, 'discard')
})

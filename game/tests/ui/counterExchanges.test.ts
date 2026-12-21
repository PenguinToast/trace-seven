import test from 'node:test'
import assert from 'node:assert/strict'
import type { View } from '../../types.ts'
import { english } from '../../engine/messages.ts'
import { cardIntent, quickAbility } from '../../ui/table/cardIntent.ts'
import { canBuffer, repeatLimit } from '../../ui/table/repeatAction.ts'
import { reopen } from '../engine/restore.ts'
import { fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function shortcut(v: View, uid: string) {
  const f = v.rig.find(p => p.uid === uid)!
  return cardIntent(v, f, v.actions.filter(a => a.card === uid), { quick: true })
}

test('Counter exchanges quote the actual payment and keep the same offers and outcomes after restore', () => {
  for (const [id, type, delta] of [
    ['cache', 'virus', 1], ['coalescence', 'power', 2], ['study_guide', 'power', -2],
    ['reboot_study_guide', 'power', -2], ['hyperbaric', 'power', -2],
  ] as const) {
    const g = fixture()
    g.active = 'runner'
    const p = install(g, id)
    start(g)
    const v = g.project('runner')
    const action = shortcut(v, p.uid)?.action
    assert(action && canBuffer(v, action), id)
    const count = p.counters[type] ?? 0
    if (delta > 0) {
      assert.equal(repeatLimit(v, action), count)
      assert.deepEqual(shortcut(v, p.uid)?.boardPrice?.counter, { type, count: 1 })
      assert.equal(english(action.terms!.effect), 'Gain ' + delta + '₡')
    } else {
      assert.equal(english(action.terms!.cost!), '2₡')
      assert.equal(action.creditCost, -delta)
    }
    assert(!g.project('corp').actions.some(a => a.card === p.uid))
    for (const match of [g, reopen(g)]) {
      assert.deepEqual(shortcut(match.project('runner'), p.uid)?.action, action)
      match.apply('runner', action.key)
      assert.equal(match.runner.credits, v.runner.credits + delta)
      assert.equal(match.rig.find(t => t.uid === p.uid)!.counters[type], count - Math.sign(delta))
    }
  }
})

test('A live shared pool disables local counter shortcuts until only the named copy can pay', () => {
  for (const own of [0, 2]) {
    const g = fixture()
    g.active = 'runner'
    const p = install(g, 'cache'), shared = install(g, 'hivemind')
    p.counters.virus = own
    shared.counters.virus = 1
    start(g)
    const before = g.project('runner')
    const a = before.actions.find(a => a.card === p.uid)!
    assert(!shortcut(before, p.uid)?.action)
    assert(!a.quickAbility && !canBuffer(before, a))
    g.apply('runner', a.key)
    if (own) {
      assert.deepEqual(g.project('runner').actions.map(a => a.card), [p.uid, shared.uid])
      step(g, 'select', shared)
    }
    assert.equal(shared.counters.virus, 0)
    assert.equal(p.counters.virus, own)
    assert.equal(g.runner.credits, before.runner.credits + 1)
    const after = g.project('runner')
    if (own) assert.equal(repeatLimit(after, shortcut(after, p.uid)!.action!), own)
    else assert(after.unavailable?.[p.uid]?.[0].reason)
  }
})

test('Granted boosts and newly unlocked breaks prevent repeating a power purchase', () => {
  for (const id of ['study_guide', 'hyperbaric']) for (const granted of [false, true]) {
    const g = fixture()
    g.active = 'runner'
    const p = install(g, id)
    live(g, 'enigma', 'rd')
    if (granted) install(g, 'dedicated_processor')
    p.counters.power = 1
    g.runner.credits = 10
    start(g)
    const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
    g.apply('runner', run.key)
    for (let i = 0; i < 5 && g.project('runner').window !== 'encounter-ice'; i++) step(g, 'continue')
    const before = g.project('runner')
    const boosts = before.actions.filter(a => a.card === p.uid)
    assert.equal(boosts.length, granted ? 2 : 1)
    const buy = boosts.find(a => a.quickAbility)!
    assert.equal(canBuffer(before, buy), !granted)
    assert.equal(boosts.filter(a => a.quickAbility).length, 1)
    g.apply('runner', buy.key)
    const v = g.project('runner')
    const choices = v.actions.filter(a => a.card === p.uid)
    assert(choices.some(a => a.breakQuote))
    const quick = choices.filter(a => a.quickAbility)
    assert.equal(quick.length, 1)
    assert(quickAbility(v, quick[0], 'ability'))
    assert(!quickAbility(v, quick[0]))
    assert(!canBuffer(v, quick[0]))
    assert.notEqual(shortcut(v, p.uid)?.action, quick[0])
  }
})

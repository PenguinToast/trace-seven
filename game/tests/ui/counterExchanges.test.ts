import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import type { View } from '../../types.ts'
import { english } from '../../engine/messages.ts'
import { cardIntent, quickAbility } from '../../ui/table/cardIntent.ts'
import { canBuffer, repeatLimit } from '../../ui/table/repeatAction.ts'

const samples = examples('counterExchanges')

function shortcut(v: View, uid: string) {
  const f = v.rig.find(p => p.uid === uid)!
  return cardIntent(v, f, v.actions.filter(a => a.card === uid), { quick: true })
}

test('Counter exchanges quote the actual payment and keep the same offers after restore', () => {
  for (const [index, [id, type, delta]] of ([
    ['cache', 'virus', 1], ['coalescence', 'power', 2], ['study_guide', 'power', -2],
    ['reboot_study_guide', 'power', -2], ['hyperbaric', 'power', -2],
  ] as const).entries()) {
    const v = samples.view('counter-exchanges-quote-the-actual/runner', index)
    const p = v.rig.find(p => p.id === id)!
    const action = shortcut(v, p.uid)?.action
    assert(action && canBuffer(v, action), id)
    const count = p.counters?.[type] ?? 0
    if (delta > 0) {
      assert.equal(repeatLimit(v, action), count)
      assert.deepEqual(shortcut(v, p.uid)?.boardPrice?.counter, { type, count: 1 })
      assert.equal(english(action.terms!.effect), 'Gain ' + delta + '₡')
    } else {
      assert.equal(english(action.terms!.cost!), '2₡')
      assert.equal(action.creditCost, -delta)
    }
    assert(!samples.view('counter-exchanges-quote-the-actual/corp', index).actions.some(a => a.card === p.uid))
    for (const frame of [index * 2, index * 2 + 1]) {
      assert.deepEqual(shortcut(samples.view('counter-exchanges-quote-the-actual/runner2', frame), p.uid)?.action, action)
    }
  }
})

test('A live shared pool disables local counter shortcuts until only the named copy can pay', () => {
  for (const own of [0, 2]) {
    const p = { uid: 'sUaCutnJ_P4ii2', id: 'cache' }, shared = { uid: '86UT8AlWwvFZes', id: 'hivemind' }
    const before = samples.view('live-shared-pool-disables-local/before', own / 2)
    const a = before.actions.find(a => a.card === p.uid)!
    assert(!shortcut(before, p.uid)?.action)
    assert(!a.quickAbility && !canBuffer(before, a))
    if (own) {
      assert.deepEqual(samples.view('live-shared-pool-disables-local/runner').actions.map(a => a.card), [p.uid, shared.uid])
    }
    const after = samples.view('live-shared-pool-disables-local/after', own / 2)
    if (own) assert.equal(repeatLimit(after, shortcut(after, p.uid)!.action!), own)
    else assert(after.unavailable?.[p.uid]?.[0].reason)
  }
})

test('Granted boosts and newly unlocked breaks prevent repeating a power purchase', () => {
  for (const id of ['study_guide', 'hyperbaric']) for (const granted of [false, true]) {
    const index = (id === 'study_guide' ? 0 : 2) + Number(granted)
    const before = samples.view('granted-boosts-and-newly-unlocked/before', index)
    const p = before.rig.find(p => p.id === id)!
    const boosts = before.actions.filter(a => a.card === p.uid)
    assert.equal(boosts.length, granted ? 2 : 1)
    const buy = boosts.find(a => a.quickAbility)!
    assert.equal(canBuffer(before, buy), !granted)
    assert.equal(boosts.filter(a => a.quickAbility).length, 1)
    const v = samples.view('granted-boosts-and-newly-unlocked/runner', index)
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

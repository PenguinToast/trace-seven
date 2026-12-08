import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { recyclingPlan } from '../../ai/corp/recyclePlan.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

test('A recycling accelerator pays for only the remaining counter, using a facedown agenda first', () => {
  const g = fixture()
  g.active = 'corp'
  const target = put(g, 'false_lead', 'new')
  target.counters.advancement = 2
  add(g, 'greenmail', 'discard').faceup = true
  add(g, 'offworld_office', 'discard')
  add(g, 'send_a_message', 'discard')
  add(g, 'greenmail')
  const x = context(g.project('corp'), 'hard', {}, { sure_gamble: 3 })
  const plan = recyclingPlan(x, x.roots[0], 2)
  assert.deepEqual(plan.fromArchives.map(t => t.id), ['offworld_office'])
  assert.deepEqual(plan.fromHand, [])
})

test('The scoring agenda cannot fund itself and Kingmaking keeps one eligible agenda in HQ', () => {
  const g = fixture()
  g.active = 'corp'
  add(g, 'kingmaking')
  add(g, 'false_lead')
  add(g, 'offworld_office')
  add(g, 'greenmail')
  const x = context(g.project('corp'), 'hard', {}, { sure_gamble: 3 })
  const target = x.v.corp.hand.find(t => t.id === 'kingmaking')!
  const plan = recyclingPlan(x, target, 2)
  assert.equal(plan.fromHand.length, 2)
  assert.ok(plan.fromHand.some(t => t.id === 'offworld_office'))
  assert.ok(!plan.fromHand.includes(target))
})

test('The winning agenda goes to the safer pile as access events and ice change', () => {
  // Four cards in each pile after payment. One extra access can tip the comparison.
  for (const guard of ['hq', 'rd', undefined]) {
    const g = fixture()
    g.active = 'corp'
    g.corp.deck.length = 3
    g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    if (guard) rez(g, 'palisade', guard)
    put(g, 'false_lead', 'new').counters.advancement = 2
    add(g, 'send_a_message')
    add(g, 'greenmail')
    for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
    add(g, 'sure_gamble')
    for (const event of ['eye_for_an_eye', 'trick_shot']) {
      const x = context(g.project('corp'), 'hard', {}, { [event]: 3 })
      const plan = recyclingPlan(x, x.roots[0], 2)
      const hide = guard === 'rd' || (!guard && event === 'eye_for_an_eye')
      assert.deepEqual(plan.fromHand.map(t => t.id), [hide ? 'send_a_message' : 'greenmail'])
    }
  }
})

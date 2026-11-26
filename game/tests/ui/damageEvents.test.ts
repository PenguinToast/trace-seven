import assert from 'node:assert/strict'
import test from 'node:test'
import { damageEvents } from '../../ui/table/damageEvents.ts'
import { add, exercise, fixture, live } from '../rulings/corpRulingsHelpers.ts'

test('A damage instruction waits for prevention and only reports the amount suffered', () => {
  const g = fixture()
  const ice = live(g, 'karuna', 'hq')
  live(g, 'prana_condenser')
  const before = g.project('runner')
  g.log('Karunā · Do 2 net damage.')
  const hit = g.damage(2, 'net', ice)
  assert.equal(hit.next().done, false)
  const interrupt = g.project('runner')
  assert.deepEqual(damageEvents(before, interrupt), [])
  const resolved = hit.next(0)
  assert.ok(resolved.done)
  const after = g.project('runner')
  assert.deepEqual(damageEvents(interrupt, after), [{
    type: 'net', amount: 1, source: ice.card.title, lethal: false, lost: [resolved.value[0].card.title],
  }])
  exercise(g.damage(1, 'net', ice))
  assert.deepEqual(damageEvents(after, g.project('runner')), [])
})

test('Batched hits distinguish duplicate losses from other trashes and immediate redraws', () => {
  const g = fixture()
  for (const card of g.runner.hand.slice()) g.move(card, 'deck')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const before = g.frame()
  exercise(g.damage(2, 'meat'))
  exercise(g.trash(g.runner.hand[0]))
  add(g, 'conduit')
  exercise(g.damage(1, 'core'))
  exercise(g.draw('runner', 3))
  for (const side of ['runner', 'corp'] as const) {
    const after = g.project(side)
    assert.equal(after.runner.hand.length, before[side].runner.hand.length)
    assert.deepEqual(damageEvents(before[side], after).map(h => [h.type, h.amount, h.lost]), [
      ['meat', 2, ['Sure Gamble', 'Sure Gamble']],
      ['core', 1, ['Conduit']],
    ])
    assert.deepEqual(damageEvents(after, g.project(side)), [])
  }
})

test('Only the last hit flatlines, and its concealed source is disclosed only to its owner', () => {
  const g = fixture()
  const hidden = add(g, 'neurospike')
  g.runner.hand.length = 1
  const before = g.frame()
  const [lost] = exercise(g.damage(1, 'net'))
  assert.throws(() => exercise(g.damage(1, 'net', hidden)))
  const after = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    assert.deepEqual(damageEvents(before[side], after[side]), [
      { type: 'net', amount: 1, source: undefined, lethal: false, lost: [lost.card.title] },
      { type: 'net', amount: 1, source: side === 'corp' ? hidden.card.title : undefined, lethal: true, lost: [] },
    ])
  }
  assert.deepEqual(damageEvents(before.runner, after.corp), [])
})

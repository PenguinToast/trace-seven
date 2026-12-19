import assert from 'node:assert/strict'
import test from 'node:test'
import { dimensions } from '../neural/encode2.ts'
import { orderCoverage, replayCurrent } from './reaction_check.ts'
import { plans, probe } from './run_start_probe.ts'
import { plans as stealPlans, probe as steal } from './steal_order_probe.ts'
import { CORP_PROFILE, CURRENT_PROFILE } from './tensor.ts'

test('Compact 9 preserves the legal run-start prefix through an alternate reaction order', () => {
  const plan = [...plans()].find(p => p.name === 'cash' && p.runner![0] === 0)!
  const original = probe(plan)
  const current = replayCurrent(original)
  assert.ok(original[0].type === 'game' && original[0].tensorProfile === CORP_PROFILE)
  assert.ok(current[0].type === 'game' && current[0].tensorProfile === CURRENT_PROFILE)
  assert.ok(current.some((row, i) => {
    const before = original[i]
    return row.type === 'step' && before.type === 'step' &&
      row.tensor?.some((word, j) => word !== before.tensor?.[j])
  }))
  const coverage = orderCoverage(true)
  coverage.onMatch(current)
  const missing = coverage.alternatives().find(x => x.event === 'runStart')!
  const branch = missing.replay()
  const at = missing.step + 1
  assert.deepEqual(branch.slice(0, at), current.slice(0, at))
  const old = current[at], next = branch[at]
  assert.ok(old.type === 'step' && next.type === 'step')
  assert.notEqual(old.choice, next.choice)
  assert.deepEqual({ ...old, choice: next.choice }, next)
  assert.equal(next.actions[next.choice].id, missing.first)
  assert.deepEqual(replayCurrent(branch), branch)
})

test('Changing the reaction tensor profile cannot hide a changed chance tape', () => {
  const rows = probe([...plans()][0])
  const step = rows[1]
  assert.ok(step.type === 'step' && step.chance.length)
  rows[1] = { ...step, chance: [] }
  assert.throws(() => replayCurrent(rows), /Changed reaction trace/)
})

test('The pending steal prompt links to retained Tucana, separate from its recovered HQ copy', () => {
  const original = steal([...stealPlans()].find(p => p.name === 'retained')!)
  const offer = replayCurrent(original).find(row => row.type === 'step' && row.side === 'corp' &&
    row.actions[0].answer !== undefined &&
    row.view.focus && 'id' in row.view.focus && row.view.focus.id === 'tucana')
  assert.ok(offer?.type === 'step' && offer.tensor)
  assert.deepEqual(offer.actions.map(a => a.answer), [true, false])
  const { tensor } = offer
  const board = 4 + dimensions.state
  const actions = board + dimensions.board * tensor[0]
  const slot = tensor[actions + 2]
  const focus = board + dimensions.board * (slot - 1)
  assert.equal(tensor[focus + 1], 18)
  assert.equal(tensor[focus + 15], 1)
  assert.equal(tensor[actions + dimensions.actions + 2], slot)
  const hand = Array.from({ length: tensor[0] }, (_, i) => board + dimensions.board * i)
    .find(i => tensor[i + 1] === 5 && tensor[i] === tensor[focus])
  assert.ok(hand !== undefined)
  assert.equal(tensor[hand + 15], 0)
})

import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { economySearch } from '../../ai/runner/economySearch.ts'
import { add, fixture } from '../rulings/rigCases.ts'

function bank(stack: string[], credits = 2) {
  const g = fixture()
  g.runner.deck.length = 0
  const list: Record<string, number> = {}
  for (const id of ['sure_gamble', 'femme_fatale', 'inti']) {
    add(g, id)
    list[id] = 1
  }
  for (const id of stack) {
    add(g, id, 'deck')
    list[id] = (list[id] ?? 0) + 1
  }
  g.runner.credits = credits
  g.runner.clicks = 3
  g['current'] = { phase: 'action', side: 'runner', options: g['clickActions']('runner') }
  const v = g.project('runner')
  v.decklist = list
  const x = context(v, 'hard', {}, { ice_wall: 3 })
  const options = v.actions.map(action => ({ action, score: 5, reason: '' }))
  const basic = options.find(p => p.action.kind === 'credit')!
  return { x, basic, options }
}

const blanks = ['mimic', 'mimic', 'mimic', 'diesel', 'diesel', 'diesel', 'clone_chip', 'clone_chip']

test('Either cheap payout can fund the held event, regardless of the unseen stack order', () => {
  const stack = ['easy_mark', 'strike_fund', ...blanks]
  for (const order of [stack, [...stack].reverse()]) {
    const { x, basic, options } = bank(order)
    const pick = economySearch(x, basic, options)
    assert.deepEqual(rank(x)?.contingent, pick.contingent)
    assert.equal(pick.action.kind, 'draw')
    assert.deepEqual(pick.contingent, ['easy_mark', 'strike_fund'].map(id =>
      ({ observation: id, probability: 0.1, path: ['draw', id, 'sure_gamble'] })))
  }
})

test('Misses count, and two known credits can beat drawing for a shortcut', () => {
  for (const { x, basic, options } of [
    bank(['easy_mark', ...blanks]), bank(['easy_mark', 'strike_fund', ...blanks], 3),
  ]) assert.equal(economySearch(x, basic, options), basic)
})

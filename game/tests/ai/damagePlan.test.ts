import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play } from '../rulings/rigCases.ts'

function turn(credits: number, tags: number, grip: number, hand: string[], clicks = 3, draw?: string) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  g.runner.tags = tags
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  for (const id of hand) add(g, id)
  if (draw) add(g, draw, 'deck')
  const memory: Memory = {}
  const actions: string[] = []
  const drive = () => play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    v.decklist = { hedge_fund: 8 }
    for (const id of [...hand, ...(draw ? [draw] : [])]) v.decklist[id] = (v.decklist[id] ?? 0) + 1
    const key = choose(v, 'hard', memory, { sure_gamble: 3 })
    const i = v.actions.findIndex(a => a.key === key)
    const a = v.actions[i]
    if (v.phase === 'action') actions.push(a.id ?? a.kind)
    return i
  })
  try { drive() } catch (error) {
    if (!g.winner) throw error
  }
  return { actions, winner: g.winner }
}

test('A tagged Runner with three cards can be finished by taking two credits before the hit', () => {
  const result = turn(1, 2, 3, ['hedge_fund', 'fujii_asset_retrieval', 'end_of_the_line'])
  assert.deepEqual(result.actions, ['credit', 'credit', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
})

test('A tag can power a first hit and then be spent, but cannot pay for two hits', () => {
  const result = turn(4, 1, 4, ['mindscaping', 'end_of_the_line'])
  assert.deepEqual(result.actions, ['credit', 'mindscaping', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
  const other = turn(5, 1, 4, ['end_of_the_line', 'end_of_the_line'])
  assert.notEqual(other.actions[0], 'credit')
})

test('Draw for a live finish only if it can still be funded and played this turn', () => {
  const run = (credits: number, grip: number, draw = 'end_of_the_line') => turn(credits, 1, grip, ['petty_cash'], 2, draw)
  const result = run(3, 3)
  assert.deepEqual(result.actions, ['draw', 'end_of_the_line'])
  assert.equal(result.winner, 'corp')
  assert.notEqual(run(3, 4).actions[0], 'draw')
  assert.notEqual(run(2, 3).actions[0], 'draw')
  assert.notEqual(run(3, 3, 'hedge_fund').actions[0], 'draw')
})

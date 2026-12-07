import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

function turn(credits: number, tags: number, grip: number, hand: string[], clicks = 3, draw?: string) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  g.runner.tags = tags
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  for (const id of hand) add(g, id)
  if (draw) add(g, draw, 'deck')
  return pilot(g, [...hand, ...(draw ? [draw] : [])])
}

function pilot(g: ReturnType<typeof fixture>, cards: string[]) {
  const memory: Memory = {}
  const actions: string[] = []
  const drive = () => play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    v.decklist = { hedge_fund: 8 }
    for (const id of cards) v.decklist[id] = (v.decklist[id] ?? 0) + 1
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

test('Hard keeps the last tag unless the available damage goes past the grip', () => {
  const hand = ['end_of_the_line', 'mindscaping', 'mindscaping']
  const finish = turn(7, 1, 5, hand)
  assert.deepEqual(finish.actions, ['mindscaping', 'mindscaping', 'end_of_the_line'])
  assert.equal(finish.winner, 'corp')
  assert.ok(!turn(6, 1, 5, hand, 2).actions.includes('end_of_the_line'))
  assert.ok(!turn(3, 1, 4, ['end_of_the_line'], 1).actions.includes('end_of_the_line'))
  assert.equal(turn(3, 2, 4, ['end_of_the_line'], 1).actions[0], 'end_of_the_line')
})

test('Hard funds extra terminal tags only when the play is live and the payment reachable', () => {
  function oppo(credits: number, threat: boolean) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 2
    g.corp.credits = credits
    g.flags.lastTrash = 1
    if (threat) g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    const hand = ['oppo_research', 'bladderwort']
    for (const id of hand) add(g, id)
    const { actions } = pilot(g, hand)
    return { first: actions[0], tags: g.runner.tags }
  }
  assert.deepEqual(oppo(6, true), { first: 'credit', tags: 4 })
  assert.notEqual(oppo(5, true).first, 'credit')
  assert.notEqual(oppo(6, false).first, 'credit')
})

test('Hard breaks a fast-score tie with the agenda and asset damage it can afford', () => {
  for (const credits of [6, 5]) {
    const g = fixture('au_co_the_gold_standard_in_clones')
    g.active = 'corp'
    g.corp.clicks = 3
    g.corp.credits = credits
    put(g, 'moon_pool', 'new')
    put(g, 'phat_gioan_baotixita', 'new')
    add(g, 'sure_gamble')
    const hit = add(g, 'see_how_they_run')
    add(g, 'longevity_serum')
    add(g, 'fujii_asset_retrieval', 'discard')
    add(g, 'false_lead', 'discard')
    const result = pilot(g, ['moon_pool', 'phat_gioan_baotixita', 'see_how_they_run', 'longevity_serum',
      'fujii_asset_retrieval', 'false_lead'])
    assert.equal(hit.zone === 'scored', credits === 6)
    assert.equal(result.winner === 'corp', credits === 6)
  }
})

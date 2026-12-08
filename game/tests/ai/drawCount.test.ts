import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { agenda } from '../rulings/corpRulingsHelpers.ts'
import { add, fire, fixture, play, rez, run, type Answer } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function corpDecision(g: ReturnType<typeof fixture>): Answer {
  const list: Record<string, number> = {}
  for (const t of [...g.corp.deck, ...g.corp.hand, ...g.corp.discard, ...g.corp.scored, ...g.servers.flatMap(s => [...s.root, ...s.ice])])
    list[t.id] = (list[t.id] ?? 0) + 1
  return d => {
    const v = decisionView(g, d)
    v.decklist = list
    const key = choose(v, 'hard', {}, { sure_gamble: 8 })
    return v.actions.findIndex(a => a.key === key)
  }
}

test('Kingmaking digs past a full HQ for a winning point only while a target remains in R&D', () => {
  function score(zone: 'deck' | 'hand' | 'discard') {
    const g = fixture()
    g.active = 'corp'
    g.addToScore(add(g, 'send_a_message'))
    const target = add(g, 'greenmail', zone)
    while (g.corp.hand.length < 5) add(g, 'hedge_fund')
    const king = agenda(g, 'kingmaking')
    const before = g.corp.deck.length
    const resolve = () => play(g.score(king), corpDecision(g))
    if (zone === 'discard') resolve()
    else assert.throws(resolve, () => g.winner === 'corp')
    return [before - g.corp.deck.length, g.corp.scored.includes(target)]
  }
  assert.deepEqual(score('deck'), [3, true])
  assert.deepEqual(score('hand'), [0, true])
  assert.deepEqual(score('discard'), [0, false])
})

test('Vampyronassa protects a clean HQ, dilutes agendas during a run and reserves the mandatory draw', () => {
  function draws(hand: string, deck: string, size: number) {
    const g = fixture()
    g.corp.deck.length = 0
    for (let i = 0; i < size; i++) add(g, deck, 'deck')
    add(g, hand)
    const ice = rez(g, 'vampyronassa')
    run(g, ice)
    fire(g, ice, 3, corpDecision(g))
    return size - g.corp.deck.length
  }
  assert.equal(draws('hedge_fund', 'greenmail', 3), 0)
  assert.equal(draws('greenmail', 'hedge_fund', 3), 2)
  assert.equal(draws('greenmail', 'hedge_fund', 2), 1)
  assert.equal(draws('greenmail', 'hedge_fund', 1), 0)
})

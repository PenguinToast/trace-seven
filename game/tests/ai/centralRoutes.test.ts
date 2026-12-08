import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function first(g: ReturnType<typeof fixture>) {
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 10
  g.runner.credits = 4
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  // Fixtures start with extra cards. Register exactly the copies in play.
  const list: Record<string, number> = {}
  for (const t of [...g.corp.deck, ...g.corp.hand, ...g.corp.discard, ...g.corp.scored,
    ...g.runner.scored, ...g.servers.flatMap(s => s.ice)]) list[t.id] = (list[t.id] ?? 0) + 1
  v.decklist = list
  const { action } = decide(v, 'hard', {}, { sure_gamble: 3, ...Object.fromEntries(g.rig.map(t => [t.id, 1])) })
  return [action.id, action.server]
}

test('Protect the actual approach to R&D when another central has the weaker ice', () => {
  for (const [id, site] of [['eru_ayase_pessoa', 'archives'], ['beatriz_friere_gonzalez', 'hq']]) {
    const g = fixture()
    put(g, id)
    rez(g, 'palisade', 'rd')
    g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    add(g, 'send_a_message', 'deck')
    add(g, 'palisade')
    assert.deepEqual(first(g), ['palisade', site])
  }
})

test('A recycling score can put winning agendas into an otherwise clean R&D', () => {
  function action(protectedRD: boolean, winning: boolean) {
    const g = fixture()
    g.corp.deck.length = 4
    g.addToScore(add(g, 'send_a_message'), 'runner')
    if (winning) g.corp.extraPoints = g.goal - 1
    g.check()
    if (protectedRD) rez(g, 'palisade', 'rd')
    add(g, 'palisade')
    add(g, 'fujii_asset_retrieval', 'discard')
    add(g, 'fujii_asset_retrieval')
    add(g, 'moon_pool')
    add(g, 'false_lead')
    return first(g)
  }
  assert.deepEqual(action(false, false), ['palisade', 'rd'])
  assert.equal(action(true, false)[0], 'false_lead')
  assert.equal(action(false, true)[0], 'false_lead')
})

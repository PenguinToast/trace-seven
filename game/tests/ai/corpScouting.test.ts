import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { add, fixture, rez } from '../rulings/rigCases.ts'

test('A seen Finality adds a limited premium only to a vulnerable, valuable R&D', () => {
  const g = fixture('nbn_reality_plus', 'rene_loup_arcemont_party_animal')
  const ice = add(g, 'palisade')
  add(g, 'sure_gamble')
  function priority(seen: boolean, agenda = true) {
    const v = g.project('corp')
    v.decklist = { hedge_fund: v.corp.deck - Number(agenda), palisade: 1, offworld_office: Number(agenda) }
    if (seen) v.runner.discard = [{ uid: 'used', id: 'finality' }]
    const x = context(v, 'hard', {})
    const rd = x.server('rd')!
    return { bonus: x.strategy.repeatRD, score: installIce(x, rd, x.face(ice.uid)!, false).score }
  }
  // The only card in the grip cannot pay for itself and a core damage.
  assert.equal(priority(true).bonus, 0)
  add(g, 'sure_gamble')
  g.runner.credits = 1
  assert.equal(priority(true).bonus, 0)
  g.runner.credits = 2
  // At most two more copies among two cards in grip and eight in stack.
  const estimate = priority(true)
  assert.ok(Math.abs(estimate.bonus - 3 * (1 - 8 / 10 * 7 / 9)) < 1e-10)
  assert.ok(estimate.score > priority(false).score)
  assert.ok(estimate.score < 10)
  assert.equal(priority(true, false).score, priority(false, false).score)
  rez(g, 'palisade', 'rd')
  assert.equal(priority(true).score, priority(false).score)
})

test('A possible HQ run accounts for the discount on Tailgate and the tag restriction on Eye for an Eye', () => {
  const g = fixture('nbn_reality_plus', 'zahya_sadeghi_versatile_smuggler')
  add(g, 'sure_gamble')
  g.runner.credits = 2
  const bonus = (id: string) => context(g.project('corp'), 'hard', { shown: { [id]: 1 } }).strategy.repeatHQ
  assert.equal(bonus('tailgate'), 0)
  rez(g, 'palisade', 'hq')
  assert.ok(bonus('tailgate') > 0)
  assert.ok(bonus('eye_for_an_eye') > 0)
  g.runner.tags = 1
  assert.equal(bonus('eye_for_an_eye'), 0)
})

test('Only a rich R&D pulls the next ice away from a scoring remote after a Finality reveal', () => {
  const g = fixture('nbn_reality_plus', 'rene_loup_arcemont_party_animal')
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 6
  rez(g, 'palisade', 'hq')
  add(g, 'palisade')
  add(g, 'offworld_office')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  function destination(agendas: number, seen: boolean) {
    v.decklist = { palisade: 2, offworld_office: 1, project_ingatan: agendas,
      hedge_fund: 3, hansei_review: 2, seamless_launch: 3 - agendas }
    const key = choose(v, 'hard', seen ? { shown: { finality: 1 } } : {})
    return v.actions.find(a => a.key === key)?.server
  }
  assert.equal(destination(3, false), 'new')
  assert.equal(destination(3, true), 'rd')
  assert.equal(destination(1, true), 'new')
})

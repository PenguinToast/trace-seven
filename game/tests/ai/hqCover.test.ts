import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { bonusAction, mirrormorph } from '../../ai/corp/mirrormorph.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Cover the last winning agenda in HQ unless the next draw is dangerous or a credit buys a stop', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 5
  g.runner.extraPoints = g.goal - 2
  g.check()
  add(g, 'offworld_office')
  add(g, 'retribution')
  add(g, 'retribution')
  add(g, 'offworld_office', 'deck')
  function choose(top?: string[]) {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    v.decklist = { hedge_fund: 8, retribution: 2, offworld_office: 2,
      palisade: v.servers.find(s => s.id === 'rd')!.ice.length,
      pharos: v.servers.find(s => s.id === 'hq')!.ice.length }
    return rank({ ...context(v, 'hard', {}, { sure_gamble: 8 }), rd: top })!.action.kind
  }
  assert.equal(choose(), 'draw')
  assert.equal(choose(['hedge_fund', 'offworld_office']), 'credit')
  rez(g, 'palisade', 'rd')
  assert.equal(choose(['offworld_office']), 'credit')
  const ice = put(g, 'pharos', 'hq')
  g.corp.credits = ice.card.cost! - 1
  assert.equal(choose(), 'credit')
})

test('Mirrormorph keeps a cover card unless the bonus install can defend flooded HQ', () => {
  const g = fixture(mirrormorph)
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 2
  g.check()
  add(g, 'offworld_office')
  add(g, 'offworld_office')
  add(g, 'palisade')
  const bonus = () => bonusAction(context(g.project('corp'), 'hard',
    { mirrorActions: ['operation', 'draw', 'credit'] }, { cleaver: 1 })).score > 0
  assert.ok(bonus())
  put(g, 'cleaver')
  assert.ok(!bonus())
})

test('A last-click layer on R&D should not leave a winning steal alone in HQ', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 6
  g.runner.extraPoints = g.goal - 1
  g.check()
  put(g, 'palisade', 'hq')
  put(g, 'whitespace', 'rd')
  put(g, 'ansel_1_0', 'rd')
  add(g, 'orbital_superiority')
  add(g, 'tithe')
  for (let i = 0; i < 2; i++) add(g, 'offworld_office', 'deck')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  put(g, 'shibboleth')
  put(g, 'revolver')
  put(g, 'wake_implant_v2a_jrj').counters.power = 2
  function choose(credits: number) {
    g.runner.credits = credits
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    v.decklist = { hedge_fund: 8, offworld_office: 2, orbital_superiority: 1, tithe: 1,
      palisade: 1, whitespace: 1, ansel_1_0: 1 }
    return rank(context(v, 'hard', {}, { cleaver: 1, sure_gamble: 10, shibboleth: 1,
      revolver: 1, wake_implant_v2a_jrj: 1 }))!.action
  }
  assert.equal(choose(1).server, 'rd') // Installing Cleaver and getting through HQ is too expensive.
  assert.equal(choose(9).kind, 'draw')
})

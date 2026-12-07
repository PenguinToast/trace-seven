import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put } from '../rulings/rigCases.ts'
import { context } from '../../ai/context.ts'
import { corpInstall } from '../../ai/corp/install.ts'
import { skip } from '../../ai/shared.ts'
import { decision } from './rezPilot.ts'

test('Keep a last-click mine in HQ against free trash when funded, but still build needed income', () => {
  for (const credits of [6, 15]) {
    const g = fixture('haas_bioroid_precision_design', 'rene_loup_arcemont_party_animal')
    put(g, 'gourmand')
    const mine = add(g, 'regolith_mining_license')
    add(g, 'send_a_message')
    g.active = 'corp'
    g.corp.clicks = 1
    g.corp.credits = credits
    play(g['actionPhase']('corp', g.corp), d => decision(g, d))
    assert.equal(mine.zone, credits === 6 ? 'installed' : 'hand')
    if (credits === 15) assert.equal(g.corp.hand.length, 3)
  }
})

test('Precision Design recovers a refill or a useful defense ahead of surplus income', () => {
  for (const target of ['predictive_planogram', 'manegarm_skunkworks', 'hedge_fund', 'flood_the_market']) {
    const g = fixture('haas_bioroid_precision_design')
    g.active = 'corp'
    const agenda = put(g, 'project_ingatan', 'new')
    put(g, 'palisade', agenda.server)
    agenda.counters.advancement = 3
    add(g, 'send_a_message')
    if (target !== 'hedge_fund') add(g, 'manegarm_skunkworks', 'discard')
    if (target === 'flood_the_market') add(g, target, 'discard')
    add(g, 'predictive_planogram', 'discard')
    add(g, 'hedge_fund', 'discard')
    add(g, 'hansei_review', 'discard')
    // One mandatory draw would leave too little for Planogram.
    if (target === 'hedge_fund' || target === 'manegarm_skunkworks') g.corp.deck.length = 5
    g.corp.credits = 10
    g.corp.clicks = 0
    play(g.score(agenda), d => decision(g, d))
    assert.ok(g.corp.hand.some(p => p.id === target), target)
  }
})

test('Save the Manegarm toll when Tread Lightly would spend the bank on breakable ice', () => {
  for (const variant of ['toll', 'agenda', 'no killer', 'can afford both']) {
    const g = fixture()
    const gate = put(g, 'manegarm_skunkworks', 'new')
    const ice = put(g, 'ansel_1_0', gate.server)
    if (variant !== 'no killer') put(g, 'carmen')
    if (variant === 'agenda') put(g, 'project_ingatan', gate.server)
    add(g, 'send_a_message')
    g.corp.credits = variant === 'can afford both' ? 11 : 9
    g.runner.credits = 10
    play(g.play(add(g, 'tread_lightly')), d => {
      const run = d.options.findIndex(o => o.mode === gate.server)
      return run >= 0 ? run : decision(g, d)
    })
    assert.equal(ice.rezzed, variant !== 'toll', variant)
    if (variant === 'toll') {
      assert.ok(gate.rezzed)
      assert.equal(g.corp.credits, 7)
    }
  }
})

test('A third layer on a vacant remote must be affordable after paying the install cost', () => {
  const g = fixture()
  const room = put(g, 'whitespace', 'new').server!
  put(g, 'palisade', room)
  const ice = add(g, 'ansel_1_0')
  add(g, 'send_a_message')
  g.active = 'corp'
  g.corp.clicks = 2
  // The remaining click can earn one credit after paying two to install.
  for (const spare of [0, 1]) {
    g.corp.credits = ice.card.cost! + spare
    const x = context({ ...g.project('corp'), phase: 'action' }, 'hard', {})
    assert.equal(corpInstall(x, x.server(room)!, x.face(ice.uid)!) === skip, !spare)
  }
})

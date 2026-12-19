import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { english } from '../../engine/messages.ts'
import { runner } from './auditEventFixture.ts'
import { add, exercise, fixture, install, pass } from '../rulings/corpRulingsHelpers.ts'

function suggested(d: Decision, value: number, preview: string) {
  const choices = d.options.filter(o => o.amountOffer?.preferred)
  assert.equal(choices.length, 1)
  const offer = choices[0].amountOffer!
  assert.equal(offer.value, value)
  assert.equal(english(offer.preview!), preview)
  return d.options.indexOf(choices[0])
}

for (const [id, credits, value, change, tags, preview] of [
  ['account_siphon', 2, 2, 4, 2, 'Corp loses 2₡ · Gain 4₡ · Take 2 tags'],
  ['diversion_of_funds', 7, 5, 5, 0, 'Corp loses 5₡ · Gain 5₡'],
  ['vamp', 2, 2, -2, 1, 'Pay 2₡ · Corp loses 2₡ · Take 1 tag'],
] as const) {
  test(id + ' suggests the largest productive drain and previews both credit pools', () => {
    const g = runner(), event = add(g, id), agenda = add(g, 'project_atlas')
    g.corp.credits = credits
    g.runner.credits = event.card.cost! + 10
    exercise(g.play(event), d => {
      if (d.focus !== event || !d.options.some(o => o.amountOffer)) return pass(d)
      assert.ok(d.options.some(o => o.amountOffer?.replaces && o.amountOffer.value === 0))
      if (id === 'vamp') {
        const overpayment = d.options.find(o => o.amountOffer?.value === 10)!
        assert.equal(english(overpayment.amountOffer!.preview!), 'Pay 10₡ · Corp loses 2₡ · Take 1 tag')
      }
      return suggested(d, value, preview)
    })
    assert.equal(g.runner.credits, 10 + change)
    assert.equal(g.corp.credits, credits - value)
    assert.equal(g.runner.tags, tags)
    assert.equal(agenda.zone, 'hand')
  })
}

test('Wanton Destruction suggests emptying HQ without spending excess clicks', () => {
  const g = runner(), event = add(g, 'wanton_destruction')
  const hand = [add(g, 'project_atlas'), add(g, 'hedge_fund')]
  exercise(g.play(event), d => {
    if (d.focus !== event || !d.options.some(o => o.amountOffer)) return pass(d)
    const all = d.options.find(o => o.amountOffer?.value === 4)!
    assert.equal(english(all.amountOffer!.preview!), '4[click] · Trash 2 at random')
    return suggested(d, 2, '2[click] · Trash 2 at random')
  })
  assert.equal(g.runner.clicks, 2)
  assert.ok(hand.every(t => t.zone === 'discard'))
})

test('Power Shutdown suggests only enough cards to reach a public target, or zero if none is reachable', () => {
  for (const deckSize of [2, 5]) {
    const g = fixture()
    g.flags.lastRuns = 1
    g.corp.deck.length = deckSize
    const target = install(g, 'mimic'), other = install(g, 'gordian_blade')
    const hidden = add(g, 'self_modifying_code')
    exercise(g.installFacedown([hidden], g.runner.identity))
    const event = add(g, 'power_shutdown')
    const value = deckSize >= 3 ? 3 : 0
    let sawCount = false
    exercise(g.play(event), d => {
      if (d.focus !== event || !d.options.some(o => o.amountOffer)) return pass(d)
      sawCount = true
      assert.equal(d.options.length, deckSize + 1)
      return suggested(d, value, 'Trash ' + value + ' from R&D')
    })
    assert.ok(sawCount)
    assert.equal(g.corp.deck.length, deckSize - value)
    assert.equal(target.zone, value ? 'discard' : 'installed')
    assert.equal(other.zone, 'installed')
    assert.equal(hidden.zone, 'installed')
    assert.equal(hidden.faceup, false)
  }
})

import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { firstHeist } from '../../heist/model.ts'
import { rezQuote } from '../../engine/rez.ts'
import { cardAbilities, windowRez } from '../../engine/actions.ts'
import type { ModifierObserver } from '../../engine/api.ts'
import * as L from '../../engine/logMessages.ts'
import { cardName, english, msg } from '../../engine/messages.ts'
import { collectPrice, menuPrice, quotePrice, recordPrice } from '../../engine/priceDetails.ts'
import { pick } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, options, play, put, rez, run } from '../rulings/rigCases.ts'

test('A hidden increase and reduction disclose only their combined effect after the public rez tax', () => {
  const g = fixture()
  const tax = put(g, 'fransofia_ward')
  const first = add(g, 'nico_campaign'), second = add(g, 'hedge_fund')
  const observeCost = (observe: ModifierObserver) => {
    observe(first, -7)
    observe(tax, 1)
    observe(second, 4)
    return -2
  }
  const { parts } = collectPrice(g, undefined, observeCost)
  for (const [base, paid, hidden] of [[4, 2, -3], [1, 0, -2]]) {
    const price = quotePrice(base, parts)
    assert.equal(price.paid, paid)
    recordPrice(g, g.effect('board', L.corp(msg('Rez'))), price)
    const receipt = g.project('runner').boardReceipts!.findLast(r => r.kind === 'price')!
    const quote = menuPrice(g, add(g, 'vertigo'), base, observeCost)
    assert.equal(quote.added, 1)
    assert.equal(quote.cost, paid)
    assert.deepEqual(quote.parts, receipt.parts)
    assert.deepEqual(receipt.parts, [
      { label: cardName(tax.card), amount: 1 },
      { label: msg('Card ability'), amount: hidden },
    ])
  }
})

test('A missing modifier fails even when both the true and incomplete prices would be zero', () => {
  const g = fixture()
  const discount = put(g, 'dzmz_optimizer')
  assert.throws(() => collectPrice(g, undefined, observe => {
    observe(discount, -1)
    return -2
  }), /Price modifiers/)
})

test('Topan and Hackerspace each discount the same install once', () => {
  const g = fixture(undefined, 'topan_ormas_leader'), topan = g.runner.identity
  const host = put(g, 'hackerspace'), artist = add(g, 'the_artist')
  add(g, 'sure_gamble') // Survive Topan’s damage.
  const before = g.runner.credits
  play(g.controlled('runner', options(g, topan)[0].exec!, topan), d => pick(d, artist, host))
  assert.equal(artist.host, host)
  const view = g.project('corp')
  const price = view.boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(view.log.at(price.at - view.logCount! - 1), 'Runner installs The Artist · ' + topan.card.title)
  assert.equal(price.base, 4)
  assert.equal(price.paid, 1)
  assert.equal(before - g.runner.credits, price.paid)
  assert.deepEqual(price.parts.toSorted((a, b) => a.amount - b.amount), [
    { label: cardName(topan.card), amount: -2 },
    { label: cardName(host.card), amount: -1 },
  ])
})

test('Two rez taxes offset by Ozetti keep their full amounts in offers, shortfalls and payment', () => {
  const g = fixture()
  const ward = put(g, 'fransofia_ward'), cradle = put(g, 'cats_cradle')
  const ice = put(g, 'vertigo', 'rd'), ozetti = rez(g, 'vovo_ozetti', 'rd')
  const window = { phase: run(g, ice).phase, rez: true }
  const offer = () => cardAbilities(g, 'corp', window).find(o => o.kind === 'rez' && o.card === ice.uid)
  g.corp.credits = 0
  assert.equal(offer(), undefined)
  const { reason, quote } = windowRez(g, ice, window)
  assert.equal(quote!.added, 2)
  assert.equal(quote!.cost, 1)
  g.corp.credits = 1
  const ready = offer()!
  assert.equal(ready.creditCost, 1)
  const details = english(ready.costExplanation!)
  assert.equal(english(reason!), details + '\nRezzing costs 1₡. You’re 1₡ short.')
  assert.deepEqual(details.split('\n').sort(), [
    ward.card.title + ' +1₡', cradle.card.title + ' +1₡', ozetti.card.title + ' −2₡',
  ].sort())
  play(ready.exec!())
  assert.equal(g.corp.credits, 0)
  const receipt = g.project('runner').boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(receipt.paid, quote!.cost)
  assert.deepEqual(receipt.parts, quote!.parts)
})

test('Subsidized Defense offsets Ward and clips at zero in both the rez offer and receipt', () => {
  const heist = { ...firstHeist('docklands_pass', 2, 'subsidy', 'warehouse', 2), job: 'hq' } as const
  const g = new Match('subsidy', decks['starter-corp'], decks['starter-runner'], { heist, setup: {} })
  const ward = put(g, 'fransofia_ward'), ice = put(g, 'loot_box', 'hq')
  run(g, ice)
  const quote = rezQuote(g, ice)
  assert.equal(quote.cost, 0)
  assert.deepEqual(quote.parts, [
    { label: msg('Subsidized Defense'), amount: -1 }, { label: cardName(ward), amount: 1 },
  ])
  play(g.rez(ice))
  const receipt = g.project('runner').boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(receipt.paid, quote.cost)
  assert.deepEqual(receipt.parts, quote.parts)
})

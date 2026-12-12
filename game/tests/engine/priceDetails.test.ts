import test from 'node:test'
import assert from 'node:assert/strict'
import * as L from '../../engine/logMessages.ts'
import { cardName, msg } from '../../engine/messages.ts'
import { collectPrice, quotePrice, recordPrice } from '../../engine/priceDetails.ts'
import { pick } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, options, play, put } from '../rulings/rigCases.ts'

test('A hidden increase and reduction disclose only their combined effect after the public rez tax', () => {
  const g = fixture()
  const tax = put(g, 'fransofia_ward')
  const first = add(g, 'nico_campaign'), second = add(g, 'hedge_fund')
  const { parts } = collectPrice(g, undefined, observe => {
    observe(first, -7)
    observe(tax, 1)
    observe(second, 4)
    return -2
  })
  for (const [base, paid, hidden] of [[4, 2, -3], [1, 0, -2]]) {
    const price = quotePrice(base, parts)
    assert.equal(price.paid, paid)
    recordPrice(g, g.log(L.corp(msg('Rez'))), price)
    const receipt = g.project('runner').boardReceipts!.findLast(r => r.kind === 'price')!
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

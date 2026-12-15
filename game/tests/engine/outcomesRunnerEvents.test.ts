import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, label, next, play, put, rez } from '../rulings/rigCases.ts'

test('Blueberry Diesel buries the selected card before drawing the next two', () => {
  const g = fixture()
  const [a, b] = g.runner.deck
  const top = add(g, 'cleaver', 'deck')
  play(g.play(add(g, 'blueberry_diesel')), (d) => label(d, /Cleaver/))
  assert.equal(g.runner.deck.at(-1), top)
  assert.deepEqual(new Set(g.runner.hand), new Set([a, b]))
})

test('Spec Work and Sell Out require the correct installed type, then pay out after trashing it', () => {
  for (const [id, target] of [['spec_work', 'cleaver'], ['sell_out', 'daily_casts']]) {
    const g = fixture(), event = add(g, id)
    put(g, 'touchstone')
    assert.equal(g.canPlay(event), false)
    const p = put(g, target)
    const before = g.runner.credits
    play(g.play(event))
    assert.equal(p.zone, 'discard')
    assert.equal(g.runner.credits, before - 1 + 4)
    assert.equal(g.runner.hand.length, 2)
  }
})

test('Lie Low pays the extra click for either mode and lets the Runner keep some tags', () => {
  const g = fixture()
  g.runner.tags = 3
  play(g.play(add(g, 'lie_low')), (d) => label(d, /Remove up to|^1$/))
  assert.equal(g.runner.tags, 2)
  play(g.play(add(g, 'lie_low')))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(g.runner.clicks, 2)
})

test('Ashen Epilogue mixes all three zones but never draws itself back', () => {
  const g = fixture(), event = add(g, 'ashen_epilogue')
  const cards = [...g.runner.deck, add(g, 'cleaver'), add(g, 'overclock', 'discard')]
  play(g.play(event))
  assert.equal(event.zone, 'other')
  assert.equal(g.runner.deck.length, 0)
  assert.equal(g.runner.discard.length, 0)
  assert.equal(cards.filter((c) => c.zone === 'other').length, 5)
  assert.equal(cards.filter((c) => c.zone === 'hand').length, 5)
})

test('Concerto uses the revealed card’s printed cost to pay a trash cost with an empty pool', () => {
  const g = fixture()
  const top = add(g, 'cleaver', 'deck'), asset = add(g, 'regolith_mining_license')
  g.runner.credits = 0
  play(g.play(add(g, 'concerto')), (d) => {
    if (d.phase === 'access') return label(d, /^Trash/)
    return next(d)
  })
  assert.equal(top.zone, 'hand')
  assert.equal(asset.zone, 'discard')
  assert.equal(g.money('runner'), 0)
})

test('Bahia Bands can install the card just drawn with its second mode', () => {
  const g = fixture(), event = add(g, 'bahia_bands'), top = add(g, 'cleaver', 'deck')
  g.runner.credits = event.card.cost! + 2
  play(g.play(event), (d) => {
    const i = d.options.findIndex(o => o.mode === 'draw-2-cards' || o.mode === 'install-at-a-1-credit-discount')
    return i === -1 ? next(d) : i
  })
  assert.equal(top.zone, 'installed')
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 0)
})

test('Spree can move Hush in approach and strip Echo of every end-the-run subroutine', () => {
  const g = fixture(), old = rez(g, 'palisade', 'rd')
  const hush = put(g, 'hush'), target = rez(g, 'echo')
  const spree = add(g, 'spree')
  assert.equal(hush.host, old)
  play(g.play(spree), (d) => {
    if (d.phase === 'approach-ice' && d.side === 'runner' && hush.host === old) {
      assert.equal(spree.counters.power, 3)
      return d.options.findIndex(o => o.kind === 'ability' && o.card === spree.uid)
    }
    return next(d)
  })
  assert.equal(hush.host, target)
  assert.equal(g.flags['success:hq'], 1)
  assert.deepEqual(g.project('corp').boardReceipts!.flatMap(r => r.kind === 'counter'
    && r.uid === spree.uid && r.amount < 0 ? [r.amount] : []), [-1])
})

test('Tailgate discounts even unrezzed ice and accesses three distinct HQ cards', () => {
  const g = fixture()
  put(g, 'palisade', 'hq')
  put(g, 'palisade', 'hq')
  g.goal = 7
  for (let i = 0; i < 4; i++) add(g, 'offworld_office')
  g.runner.credits = 1
  play(g.play(add(g, 'tailgate')))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.runner.points, 6)
})

test('Take a Dive gives bad publicity only on a successful run with a resolved subroutine', () => {
  for (const id of ['tithe', 'palisade', undefined]) {
    const g = fixture()
    if (id) rez(g, id)
    add(g, 'sure_gamble')
    const event = add(g, 'take_a_dive')
    play(g.play(event))
    assert.equal(g.corp.badPub, id === 'tithe' ? 1 : 0)
    assert.equal(event.zone, 'other')
  }
})

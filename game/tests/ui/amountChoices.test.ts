import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { english } from '../../engine/messages.ts'
import { amountOffers } from '../../ui/table/amountOffers.ts'

const samples = examples('amountChoices')

// The native ui_sources/amounts.rs tests cover settlement and engine-only
// prompts. These checks exercise presentation and the original choice keys.

test('Wanton keeps a normal breach, spending zero and spending more clicks than HQ holds distinct', () => {
  const view = samples.view('wanton-keeps-normal-breach-spending/runner')
  const menu = amountOffers(view, view.actions)
  assert.ok(menu?.replaces)
  assert.deepEqual(menu.alternatives.map(a => a.label), ['Breach HQ'])
  assert.equal(menu.initial, menu.options.find(o => o.amount === 1)!.action.key)
  assert.equal(amountOffers(view, [...view.actions].reverse())?.initial, menu.initial)
  for (const spend of [0, 1, 3]) {
    const { action } = menu.options.find(o => o.amount === spend)!
    assert.notEqual(action.key, menu.alternatives[0].key)
    const preview = english(menu.caption(spend, action)!)
    assert.ok(preview.includes(spend + '[click]'))
    assert.ok(preview.includes('Trash ' + Math.min(spend, 1)))
  }

  const updated = samples.view('wanton-keeps-normal-breach-spending/updated')
  const changed = amountOffers(updated, updated.actions)!
  assert.equal(changed.initial, menu.options.find(o => o.amount === 3)!.action.key)
  const terms = (m: typeof changed) => m.options.map(o => [o.action.key, o.amount, o.action.amountOffer?.pay])
  assert.deepEqual(terms(changed), terms(menu))
})

test('a restricted wager skips forbidden amounts and submits the original key even when sorted', () => {
  const v = samples.view('restricted-wager-skips-forbidden-amounts/runner'), menu = amountOffers(v, v.actions.slice().reverse())
  assert.ok(menu)
  assert.deepEqual(menu.options.slice(0, 3).map(o => o.amount), [0, 1, 3])
  assert.equal(menu.initial, undefined)
  assert.equal(menu.options[2].action.key, v.actions.find(a => a.amountOffer?.value === 3)!.key)
  assert.equal(english(menu.caption(3, menu.options[2].action)!), 'Pay 3₡ · Odd')
  const guessing = samples.view('restricted-wager-skips-forbidden-amounts/guessing')
  assert.equal(guessing.runner.credits, v.runner.credits)
  assert.equal(amountOffers(guessing, guessing.actions), undefined)
})

test('an X install keeps the chosen counter count separate from the discounted payment', () => {
  const v = samples.view('install-keeps-the-chosen-counter/runner'), menu = amountOffers(v, v.actions)
  assert.ok(menu)
  const offer = menu.options.find(o => o.amount === 5)!
  assert.equal(offer.action.amountOffer?.pay, 2)
})

test('Angel Arena suggests all three free counters and warns that choosing zero trashes it', () => {
  const v = samples.view('angel-arena-suggests-all-three/runner'), menu = amountOffers(v, [...v.actions].reverse())!
  const zero = menu.options[0].action
  assert.equal(english(menu.caption(0, zero)!), 'Trash this card · Pay 0₡')
  assert.equal(menu.initial, menu.options[3].action.key)
})

test('Bug Out Bag suggests a refill that fits the grip and stack, preferring free counters', () => {
  for (const [index, refill] of [5, 2, 4, 3].entries()) {
    const v = samples.view('bug-out-bag-suggests-refill/runner', index)
    const menu = amountOffers(v, v.actions)!
    const initial = menu.options.find(o => o.action.key === menu.initial)!
    assert.equal(initial.amount, refill)
    assert.equal(initial.action.amountOffer?.pay, index === 3 ? 0 : refill)
  }
})

test('Vamp previews the capped credit loss and takes a tag only when credits are spent', () => {
  for (const amount of [0, 9]) {
    const v = samples.view('vamp-previews-the-capped-credit/runner'), menu = amountOffers(v, v.actions)
    assert.ok(menu?.replaces)
    const a = menu.options.find(o => o.amount === amount)!.action
    const preview = english(menu.caption(amount, a)!)
    assert.equal(preview.includes('Take 1 tag'), !!amount)
    if (amount) {
      assert.ok(amount > v.corp.credits)
      assert.ok(preview.includes('Corp loses ' + v.corp.credits + '₡'))
    }
  }
})

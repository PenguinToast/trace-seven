import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { english } from '../../engine/messages.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import { wireTerms } from '../../engine/choices.ts'
import { registry } from '../../registry.ts'
import { amountOffers } from '../../ui/table/amountOffers.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'
import { add, agenda, board, exercise, install, pick } from '../rulings/legacyBoardHelpers.ts'

function game(...hand: string[]) {
  const p = sample('runner', x => x)
  p.clicks = 4
  p.runner.hand = hand
  p.runner.credits = 16
  p.corp.hand = ['project_atlas']
  p.rig = []
  p.servers = []
  const { corp, runner } = puzzleDecks(p)
  return new Match('amount-choices', corp, runner, undefined, p)
}

test('Wanton keeps a normal breach, spending zero and spending more clicks than HQ holds distinct', () => {
  for (const spend of [undefined, 0, 1, 3]) {
    const g = game('wanton_destruction')
    g.upgradeMenu('wanton', 1)
    step(g, 'play')
    for (let i = 0; i < 8 && g.project('runner').phase !== 'choice'; i++) step(g, 'continue')
    const v = g.project('runner'), menu = amountOffers(v, v.actions)
    assert.ok(menu?.replaces)
    assert.equal(menu.initial, menu.options.find(o => o.amount === 1)!.action.key)
    assert.equal(amountOffers(v, [...v.actions].reverse())?.initial, menu.initial)
    if (spend === undefined) {
      g.apply('runner', menu.alternatives[0].key)
      g.apply('runner', g.project('runner').actions.find(a => a.access === 'steal')!.key)
      assert.equal(g.runner.scored[0]?.id, 'project_atlas')
    } else {
      const o = menu.options.find(o => o.amount === spend)!
      const preview = menu.caption(o.amount, o.action)!
      if (spend === 1) {
        const terms = (view: typeof v) => {
          const ids = g.menu()
          return new Map(view.actions.map((a, i) => [a.key, [ids[i], wireTerms(a)]]))
        }
        const original = terms(v)
        const { options } = g['current']
        for (const choice of options) {
          if (!choice.amountOffer) continue
          choice.amountOffer.preferred = choice.amountOffer.value === 3
          delete choice.amountOffer.preview
        }
        options.reverse()
        const updated = g.project('runner')
        assert.equal(amountOffers(updated, updated.actions)!.initial, menu.options.find(o => o.amount === 3)!.action.key)
        assert.deepEqual(terms(updated), original)
      }
      g.apply('runner', o.action.key)
      assert.equal(g.runner.scored.length, 0)
      assert.equal(g.runner.clicks, 3 - spend)
      assert.equal(g.corp.hand.length, spend === 0 ? 1 : 0)
      assert.ok(english(preview).includes((3 - g.runner.clicks) + '[click]'))
      assert.ok(english(preview).includes('Trash ' + (1 - g.corp.hand.length)))
    }
  }
})

test('a restricted wager skips forbidden amounts and submits the original key even when sorted', () => {
  const g = game('government_investigations', 'push_your_luck')
  step(g, 'play')
  step(g, 'play')
  const v = g.project('runner'), menu = amountOffers(v, v.actions.slice().reverse())
  assert.ok(menu)
  assert.deepEqual(menu.options.slice(0, 3).map(o => o.amount), [0, 1, 3])
  assert.equal(menu.initial, undefined)
  assert.equal(english(menu.caption(3, menu.options[2].action)!), 'Pay 3₡ · Odd')
  g.apply('runner', menu.options[2].action.key)
  const guessing = g.project('corp')
  assert.equal(guessing.runner.credits, v.runner.credits)
  assert.equal(amountOffers(guessing, guessing.actions), undefined)
  g.apply('corp', guessing.actions.find(a => a.label === 'Even')!.key)
  assert.equal(g.runner.credits, v.runner.credits + 3)
})

test('an X install keeps the chosen counter count separate from the discounted payment', () => {
  const g = game('career_fair', 'angel_arena')
  step(g, 'play')
  const v = g.project('runner'), menu = amountOffers(v, v.actions)
  assert.ok(menu)
  const offer = menu.options.find(o => o.amount === 5)!
  assert.equal(offer.action.amountOffer?.pay, 2)
  g.apply('runner', offer.action.key)
  assert.equal(g.rig.find(p => p.id === 'angel_arena')?.counters.power, 5)
  assert.equal(g.runner.credits, v.runner.credits - 2)
})

test('Angel Arena suggests all three free counters and warns that choosing zero trashes it', () => {
  for (const useDefault of [true, false]) {
    const g = game('career_fair', 'angel_arena')
    step(g, 'play')
    const v = g.project('runner'), menu = amountOffers(v, [...v.actions].reverse())!
    const zero = menu.options[0].action
    assert.equal(english(menu.caption(0, zero)!), 'Trash this card · Pay 0₡')
    assert.equal(menu.initial, menu.options[3].action.key)
    g.apply('runner', useDefault ? menu.initial! : zero.key)
    assert.equal(g.runner.credits, v.runner.credits)
    assert.equal(g.runner.discard.some(p => p.id === 'angel_arena'), !useDefault)
    assert.equal(g.rig.find(p => p.id === 'angel_arena')?.counters.power, useDefault ? 3 : undefined)
  }
})

test('Bug Out Bag suggests a refill that fits the grip and stack, preferring free counters', () => {
  for (const [stack, pool, discount, refill] of [[8, 12, 0, 5], [2, 12, 0, 2], [8, 4, 0, 4], [8, 12, 3, 3]]) {
    const g = discount ? game('career_fair', 'bug_out_bag') : game('bug_out_bag')
    g.runner.credits = pool
    while (g.runner.deck.length < stack) add(g, 'sure_gamble', 'deck')
    g.runner.deck = g.runner.deck.slice(0, stack)
    step(g, 'play')
    const v = g.project('runner'), menu = amountOffers(v, v.actions)!
    g.apply('runner', menu.initial!)
    const bag = g.rig.find(p => p.id === 'bug_out_bag')!
    assert.equal(bag.counters.power, refill)
    assert.equal(g.runner.credits, pool - refill + discount)
    exercise(g.emit('turnEnd'))
    assert.equal(g.runner.hand.length, refill)
    assert.equal(bag.zone, 'discard')
  }
})

test('City Hall suggests full tag prevention only when that can keep the Runner untagged', () => {
  for (const [incoming, pool, tags, preferred] of [[6, 12, 0, 6], [6, 10, 0, 0], [6, 12, 1, 0], [4, 8, 0, 0]]) {
    const g = board(), hall = install(g, 'new_angeles_city_hall')
    g.runner.credits = pool
    g.runner.tags = tags
    exercise(g.tag(incoming), d => {
      assert.equal(d.focus, hall)
      const i = d.options.findIndex(o => o.amountOffer?.preferred)
      assert.equal(i, preferred || -1)
      return i < 0 ? 0 : i
    })
    assert.equal(g.runner.credits, pool - 2 * preferred)
    assert.equal(g.runner.tags, tags + incoming - preferred)
  }
})

test('Expending Eminent Domain suggests covering installation without wasting the rez discount', () => {
  for (const accept of [true, false]) {
    const g = board()
    install(g, 'ping', 'hq')
    install(g, 'ice_wall', 'hq')
    const ice = add(g, 'palisade')
    const source = add(g, 'eminent_domain')
    g.apply('corp', 'stop/payment/always')
    const before = g.corp.credits
    const expend = registry[source.id].handAbilities!(g, source, 'corp', 'action')[0].exec!
    exercise(g.controlled('corp', expend, source, 'expend'), d => {
      if (!d.options.some(o => o.amountOffer)) return pick(d, ice, 'HQ', 'Decline')
      const preferred = d.options.find(o => o.amountOffer?.preferred)!
      assert.equal(preferred.mode, 2)
      return accept ? d.options.indexOf(preferred) : d.options.findIndex(o => o.mode === 0)
    })
    assert.ok(ice.rezzed)
    assert.equal(ice.server, 'hq')
    assert.equal(g.corp.credits, before - 1 - (accept ? 0 : 2))
  }
})

test('Vamp previews the capped credit loss and takes a tag only when credits are spent', () => {
  for (const amount of [0, 9]) {
    const g = game('vamp')
    step(g, 'play')
    for (let i = 0; i < 8 && g.project('runner').phase !== 'choice'; i++) step(g, 'continue')
    const v = g.project('runner'), menu = amountOffers(v, v.actions)
    assert.ok(menu?.replaces)
    const a = menu.options.find(o => o.amount === amount)!.action
    const preview = english(menu.caption(amount, a)!)
    g.apply('runner', a.key)
    assert.equal(g.runner.tags, amount ? 1 : 0)
    assert.equal(g.runner.credits, v.runner.credits - amount)
    assert.equal(preview.includes('Take 1 tag'), !!amount)
    if (amount) {
      assert.ok(amount > v.corp.credits)
      assert.equal(g.corp.credits, 0)
      assert.ok(preview.includes('Corp loses ' + v.corp.credits + '₡'))
    } else assert.equal(g.corp.credits, v.corp.credits)
  }
})

test('Brain Rewiring suggests the grip size and draws one after returning those cards', () => {
  const g = board()
  const old = [add(g, 'diesel'), add(g, 'sure_gamble')]
  const draw = add(g, 'corroder', 'deck')
  const credits = g.corp.credits
  exercise(g.score(agenda(g, 'brain_rewiring')), d => {
    const i = d.options.findIndex(o => o.amountOffer?.preferred)
    assert.equal(d.options[i].amountOffer!.value, old.length)
    assert.equal(english(d.options[i].amountOffer!.preview!), 'Pay 2₡ · Runner draws 1 card')
    return i
  })
  assert.equal(g.corp.credits, credits - old.length)
  assert.deepEqual(g.runner.hand, [draw])
  assert.deepEqual(new Set(g.runner.deck.slice(-old.length)), new Set(old))
})

import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { knownLocations, remainingCards } from '../../ui/table/deckInventory.ts'
import { exercise, step } from '../rulings/corpRulingsHelpers.ts'

function position() {
  const base = findPuzzle('cover-charge')!
  const setup = {
    ...base,
    corp: {
      identity: base.corp.identity,
      credits: 6,
      hand: ['hedge_fund'],
      deck: ['behold', 'hedge_fund', 'offworld_office', 'hedge_fund'],
      scored: ['offworld_office'],
      discard: ['palisade'],
    },
    runner: {
      identity: base.runner.identity,
      credits: 3,
      hand: ['physarum_entangler'],
      deck: ['sure_gamble', 'physarum_entangler'],
      scored: ['offworld_office'],
    },
    servers: [{ id: 'hq', ice: [{ id: 'palisade', rezzed: false }] }, { id: 'remote1', root: ['nico_campaign'] }],
  }
  const { corp, runner } = puzzleDecks(setup)
  return new Match('inventory', corp, runner, undefined, setup)
}

test('R&D counts exclude both score areas and follow set-aside cards and returns regardless of deck order', () => {
  const g = position()
  const list = g.project('corp').decklist!
  const remaining = () => remainingCards(g.project('corp', false), 'corp', list)
  const expected = { behold: 1, hedge_fund: 2, offworld_office: 1 }
  assert.deepEqual(remaining(), expected)
  const top = g.corp.deck[0]
  g.move(top, 'other')
  assert.deepEqual(remaining(), { hedge_fund: 2, offworld_office: 1 })
  g.move(top, 'deck')
  g.shuffle('corp')
  assert.deepEqual(remaining(), expected)
  assert.equal(remainingCards(g.project('corp'), 'corp', { ...list, hedge_fund: 2 }), undefined)
})

test('Stack counts exclude programs hosted on concealed ice and are private even with an empty grip', () => {
  const g = position()
  exercise(g.install(g.runner.hand[0], undefined, Infinity))
  const v = g.project('runner')
  assert.ok(v.servers.some(s => s.ice.some(f => !f.id && f.hosted?.[0]?.id === 'physarum_entangler')))
  assert.deepEqual(remainingCards(v, 'runner', v.decklist), { physarum_entangler: 1, sure_gamble: 1 })
  const opponent = g.project('corp')
  assert.equal(remainingCards(opponent, 'runner', v.decklist), undefined)
  const hosted = knownLocations(opponent, 'runner', v.decklist!).get('physarum_entangler')
  assert.equal(hosted?.length, 1)
  assert.equal(hosted?.[0].zone, 'hosted')
})

test('Accessing Behold! leaves it in R&D and never gives the Runner a Corp inventory', () => {
  const g = position()
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
  g.apply('runner', run.key)
  step(g, 'continue')
  const v = g.project('corp')
  assert.equal(v.focus?.id, 'behold')
  assert.deepEqual(remainingCards(v, 'corp', v.decklist), { behold: 1, hedge_fund: 2, offworld_office: 1 })
  assert.equal(remainingCards(g.project('runner'), 'corp', v.decklist), undefined)
})

test('the opponent list locates only currently disclosed copies, across both score areas and outside the game', () => {
  const g = position()
  const list = g.project('corp').decklist!
  const locations = () => knownLocations(g.project('runner'), 'corp', list)
  assert.deepEqual(locations().get('offworld_office'), [{ zone: 'scored' }, { zone: 'stolen' }])
  assert.equal(locations().has('nico_campaign'), false)
  const ice = g.servers.find(s => s.id === 'hq')!.ice[0]
  const visible = locations().get('palisade') ?? []
  ice.rezzed = true
  assert.deepEqual(locations().get('palisade'), [...visible, { zone: 'installed', server: 'HQ', ice: true }])
  ice.rezzed = false
  assert.deepEqual(locations().get('palisade') ?? [], visible)

  const hedge = g.corp.hand[0]
  assert.equal(locations().has('hedge_fund'), false)
  g.move(hedge, 'other')
  assert.deepEqual(locations().get('hedge_fund'), [{ zone: 'aside' }])
  hedge.marks.resolving = 1
  assert.deepEqual(locations().get('hedge_fund'), [{ zone: 'resolving' }])
  g.removeFromGame(hedge)
  assert.deepEqual(locations().get('hedge_fund'), [{ zone: 'removed' }])
})

test('temporary HQ disclosure expires and duplicate references do not locate another copy', () => {
  const g = position()
  const list = g.project('corp').decklist!
  const v = g.project('runner')
  const revealed = { uid: 'accessed', id: 'hedge_fund' }
  v.focus = revealed
  const found = () => knownLocations(v, 'corp', list).get('hedge_fund')
  assert.equal(found(), undefined)
  v.corp.hand = [revealed, revealed]
  assert.deepEqual(found(), [{ zone: 'hand' }])
  v.corp.hand = [{ uid: 'hidden-0' }]
  assert.equal(found(), undefined)
})

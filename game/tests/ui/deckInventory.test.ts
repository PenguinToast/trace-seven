import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { runnerPuzzles } from '../../puzzles/runner.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { remainingCards } from '../../ui/table/deckInventory.ts'
import { exercise, step } from '../rulings/corpRulingsHelpers.ts'

function position() {
  const base = runnerPuzzles[0]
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
  assert.equal(remainingCards(g.project('corp'), 'runner', v.decklist), undefined)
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

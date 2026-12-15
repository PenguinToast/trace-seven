import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { breakers, blockedBreaks } from '../../engine/breakers.ts'
import { english } from '../../engine/messages.ts'
import { packBoard } from '../../engine/playback.ts'
import { needCredits } from '../../engine/requirements.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { fixture, install, live, run, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Petty Cash explains its actual price and first-action restriction privately, in HQ and Archives after restore', () => {
  const p = sample('corp', x => x)
  p.corp.hand = ['petty_cash']
  p.corp.discard = ['petty_cash']
  p.corp.credits = 2
  p.clicks = 3
  const { corp, runner } = puzzleDecks(p)
  const open = () => new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  const game = open()
  for (const g of [game, reopen(game)]) {
    const copies = [g.corp.hand[0], g.corp.discard[0]]
    const v = g.project('corp')
    for (const { uid } of copies) {
      assert(!v.actions.some(a => a.card === uid))
      const blocked = v.unavailable![uid]
      assert.equal(blocked.length, 1)
      assert.deepEqual(blocked[0].reason, needCredits(3, 2))
      assert.match(english(blocked[0].terms.cost!), /3₡/)
      assert(!('key' in blocked[0]))
      assert(!g.project('runner').unavailable?.[uid])
    }
    assert(!g.project('spectator').unavailable)
    assert(!g.project('omni').unavailable)
    assert(!Object.hasOwn(packBoard(v), 'unavailable'))
    step(g, 'credit')
    const after = g.project('corp')
    assert.equal(after.corp.credits, 3)
    for (const { uid } of copies) {
      assert(!after.actions.some(a => a.card === uid))
      assert.match(english(after.unavailable![uid][0].reason), /not finished an action/)
    }
  }
  p.corp.credits = 3
  const ready = open().project('corp')
  for (const { uid } of [ready.corp.hand[0], ready.corp.discard[0]]) {
    assert(ready.actions.some(a => a.card === uid))
    assert(!ready.unavailable?.[uid])
  }
})

test('A breaker can explain its blocked interface while retaining a legal pump', () => {
  const g = fixture()
  const blade = install(g, 'cleaver'), ice = live(g, 'palisade')
  const r = run(g)
  r.ice = ice
  r.server = ice.server!
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  g.runner.credits = 10
  const reasons = () => blockedBreaks(g, blade, 'encounter-ice').map(a => english(a.reason))
  const offers = () => breakers(g).filter(a => a.card === blade.uid)
  assert(offers().some(a => a.dynamic === 'pump'))
  assert(!offers().some(a => a.breakCount))
  assert(reasons().some(s => s.includes('Requires strength')))
  g.boost(blade, g.strength(ice))
  assert(offers().some(a => a.breakCount))
  assert.deepEqual(reasons(), [])
})

test('After the other seat plays and passes, the final combined menu still explains paid plays as open', () => {
  const g = fixture()
  const spin = live(g, 'spin_doctor')
  const agenda = install(g, 'offworld_office', 'new')
  const lunch = install(g, 'no_free_lunch')
  start(g)
  const response = g.project('runner').responses!.find(a => a.card === lunch.uid)!
  g.apply('runner', response.key)
  for (const match of [g, reopen(g)]) {
    const v = match.project('corp')
    assert.equal(v.phase, 'action')
    assert.equal(v.window, undefined)
    assert(v.actions.some(a => a.card === spin.uid))
    assert(!v.unavailable?.[spin.uid])
    assert(v.unavailable![agenda.uid].some(a => a.kind === 'score' && english(a.reason).includes('advancement counters')))
  }
})

test('A suppressed ability names the visible attachment without revealing the unrezzed host to the other seat', () => {
  const g = fixture()
  const ice = install(g, 'ezam', 'rd')
  const hush = install(g, 'hush')
  assert.equal(hush.host, ice)
  start(g)
  const blocked = g.project('corp').unavailable![ice.uid]
  const swap = blocked.find(a => english(a.terms.effect) === 'Swap with another piece of ice')!
  assert.match(english(swap.reason), /Hush/)
  assert(!g.project('runner').unavailable?.[ice.uid])
})

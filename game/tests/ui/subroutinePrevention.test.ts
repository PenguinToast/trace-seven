import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { breakPrevention, exceptionQuotes } from '../../ui/table/subroutineChoices.ts'
import { reopen } from '../engine/restore.ts'

test('A selected pair trashes only the chosen Hook and Tyr’s Hand can save one pending row after restore', () => {
  const puzzle = {
    ...findPuzzle('pressure-test')!, clicks: 3, rig: ['grappling_hook', 'grappling_hook'],
    servers: [{ id: 'hq', ice: ['heimdall_1_0'], root: [{ id: 'tyrs_hand', rezzed: true }] }],
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('hook-tyr', corp, runner, undefined, puzzle)
  g.upgradeMenu('hook-tyr', 0)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const v = g.project('runner')
  const offers = exceptionQuotes(v, v.actions).filter(a => a.exceptSub !== undefined)
  const matching = (rows: number[]) => offers.filter(a => a.breakQuote && canBreak(a.breakQuote, rows))
  assert.equal(matching([0]).length, 0)
  assert.equal(matching([0, 1, 2]).length, 0)
  assert.equal(matching([0, 2]).length, 2)
  const [spare, source] = g.rig
  const chosen = matching([0, 2]).find(a => a.card === source.uid)!
  g.apply('runner', chosen.key)
  assert.equal(source.zone, 'discard')
  assert.equal(spare.zone, 'installed')
  const c = g.project('corp')
  assert.equal(c.focus?.id, 'tyrs_hand')
  const ice = c.servers.flatMap(s => s.ice).find(t => t.uid === c.run?.ice)
  const menu = breakPrevention(ice, c.actions)!
  assert.ok(menu.offers.every(a => a.breakingCard === source.uid))
  assert.deepEqual(menu.offers.map(a => a.protectSub), [0, 2])
  const decline = reopen(g)
  decline.apply('corp', menu.skip.key)
  assert.deepEqual(decline.run!.subs.map(s => s.broken), [true, false, true])
  const v2 = decline.project('runner')
  const all = exceptionQuotes(v2, v2.actions).filter(a => a.card === spare.uid && a.breakQuote && canBreak(a.breakQuote, [1]))
  assert.equal(all.length, 1)
  const resume = reopen(g)
  resume.apply('corp', menu.offers[1].key)
  assert.deepEqual(resume.run!.subs.map(s => s.broken), [true, false, false])
  assert.ok(resume.corp.discard.some(p => p.id === 'tyrs_hand'))
})

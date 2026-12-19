import assert from 'node:assert/strict'
import test from 'node:test'
import { board } from '../../ui/table/board.ts'
import { damageRisk, encounterOffers } from '../../ui/table/encounterOffers.ts'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { add, fixture, put, rez, run } from '../rulings/rigCases.ts'

test('A hosted full break replaces only its own printed activation, on the same copy', () => {
  const start = findPuzzle('pressure-test')!
  const puzzle = { ...start, runner: { ...start.runner, credits: 10 }, rig: ['gauss'],
    servers: [{ id: 'hq', ice: ['palisade'], root: [] }] }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('hosted-offers', corp, runner, undefined, puzzle)
  const first = put(g, 'botulus'), second = put(g, 'botulus')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const v = g.project('runner')
  const menu = board(v, v.actions)
  const panel = menu.primary.filter(a => a.id === 'botulus')
  const quick = [...menu.cards.keys()].filter(a => a.dynamic === 'auto-pump-and-break')
  const { full, other } = encounterOffers(panel, quick, () => false, false, 1)
  assert.equal(full.length, 3)
  assert.equal(other.length, 0)
  assert.equal(full.find(a => a.id === 'gauss')?.boostCredits, 2)
  // Another mode and older unpaired offers must survive even if their labels match.
  const alternate = { ...panel.find(a => a.fullBreakActivation)!, fullBreakActivation: undefined }
  assert.deepEqual(encounterOffers([...panel, alternate], quick, () => false, false, 1).other, [alternate])
  g.apply('runner', full.find(a => a.card === second.uid)!.key)
  assert.equal(first.counters.virus, 1)
  assert.equal(second.counters.virus, 0)
})

test('A damage warning uses printed costs, respects prevention and never forecasts from the other seat', () => {
  const g = fixture()
  run(g, rez(g, 'diviner'))
  const risk = (n: number, odd = true) => damageRisk(g.project('runner'), n, odd)
  assert.equal(risk(1), 'flatline')
  assert.equal(risk(0), undefined)
  add(g, 'carmen')
  g.flags.success = 1
  assert.equal(risk(1), 'end')
  assert.equal(risk(1, false), undefined)
  add(g, 'gauss')
  assert.equal(risk(1), 'possible')
  assert.equal(damageRisk(g.project('corp'), 1, true), undefined)
})

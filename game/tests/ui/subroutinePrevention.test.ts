import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { boardEvents } from '../../engine/eventWindow.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { tableSounds } from '../../ui/audio/table.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { breakPrevention, exceptionQuotes, firingChoices } from '../../ui/table/subroutineChoices.ts'
import { reopen } from '../engine/restore.ts'

test('Both players hear and see an E3 break only if Tyr’s Hand lets it resolve', () => {
  const start = findPuzzle('pressure-test')!
  const puzzle = {
    ...start, runner: { ...start.runner, credits: 5 }, clicks: 3, rig: ['e3_feedback_implants'],
    servers: [{ id: 'hq', ice: ['ansel_1_0'], root: [{ id: 'tyrs_hand', rezzed: true }] }],
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('e3-tyr', corp, runner, undefined, puzzle)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const click = g.project('runner').actions.find(a => a.breakQuote)!
  const ice = click.breakQuote!.ice
  g.apply('runner', click.key, { breakPlan: { ice, subs: [0] } })
  const menu = (match: Match) => {
    const v = match.project('corp')
    return breakPrevention(v.servers.flatMap(s => s.ice).find(t => t.uid === ice), v.actions)!
  }
  g.apply('corp', menu(g).skip.key)
  const v = g.project('runner')
  g.apply('runner', v.actions.find(a => a.paidSub)!.key, { breakPlan: { ice, subs: [1] } })
  for (const prevent of [true, false]) {
    const next = reopen(g)
    const before = next.frame()
    next.apply('corp', (prevent ? menu(next).offers[0] : menu(next).skip).key)
    assert.equal(next.runner.credits, v.runner.credits - 1)
    assert.deepEqual(next.run!.subs.map(s => s.broken), [true, !prevent, false])
    for (const side of ['corp', 'runner'] as const) {
      const from = before[side], to = next.project(side)
      const sound = tableSounds(from, to, boardEvents(from, to))
      assert.equal(sound.some(s => s.cue === 'break'), !prevent)
      const row = boardChanges(from, to).find(c => c.break)!
      assert.ok(row.label?.startsWith(prevent ? 'Break prevented' : 'Broke #2'))
    }
  }
})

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

test('Street Magic keeps identical subroutines distinct after ordering one and resuming', () => {
  const puzzle = {
    ...findPuzzle('pressure-test')!, clicks: 3, rig: ['street_magic'],
    servers: [{ id: 'hq', ice: ['heimdall_1_0'], root: [] }],
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('street-order', corp, runner, undefined, puzzle)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'continue')!.key)
  const rows = (game: Match) => {
    const v = game.project('runner')
    return firingChoices(v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice), v.actions.toReversed())!
  }
  const before = rows(g)
  assert.equal(before[1].sub.label, before[2].sub.label)
  assert.notEqual(before[1].action!.key, before[2].action!.key)
  g.apply('runner', before[1].action!.key)
  const resumed = reopen(g)
  const after = rows(resumed)
  assert.deepEqual(after.map(r => r.action?.orderSub), [0, undefined, 2])
  resumed.apply('runner', after[2].action!.key)
  assert.ok(!resumed.run && !resumed.flags.success)
})

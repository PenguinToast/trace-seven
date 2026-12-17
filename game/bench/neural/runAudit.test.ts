import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'
import { AuditedMatch } from './runAudit.ts'

const advanced = (id: string) => ({ id, counters: { advancement: 4 } })
const defended = { id: 'remote1', ice: ['palisade'], root: [advanced('offworld_office')] }

function table(servers: Puzzle['servers']) {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle = {
    ...base, turns: 3, target: { kind: 'points' }, clicks: 4, rig: [], servers,
    runner: { ...base.runner, credits: 6, hand: ['pinhole_threading', 'overclock'] },
    corp: { ...base.corp, credits: 0, deck: ['hedge_fund', 'sprint', 'hedge_fund'], hand: [] },
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const game = new AuditedMatch('runner-opportunities', corp, runner, undefined, puzzle, false,
    undefined, undefined, 'headless')
  const view = () => game.project(game.actingSeat)
  function move(choose: string | ((a: Action) => boolean)) {
    const v = view()
    const action = v.actions.find(typeof choose === 'string' ? a => a.kind === choose : choose)
    assert(action, JSON.stringify(v.actions))
    if (v.side === 'runner') game.observeRunner(v)
    game.apply(v.side, action.key)
  }
  function settle() {
    for (let i = 0; i < 20 && !game.winner; i++) {
      if (view().phase === 'action') return
      move(a => a.kind === 'continue' || a.access === 'steal' || a.access === 'leave')
    }
  }
  return { move, settle, view, summary: () => game.runSummary() }
}

test('A skipped legal remote stays in the denominator through the following Corp scoring turn', () => {
  const { move, summary } = table([defended])
  for (let i = 0; i < 4; i++) move('credit')
  const row = summary().opportunities[0]
  assert.equal(row.first.kind, 'credit')
  assert.equal(row.nextCorp, null)
  assert.deepEqual(row.sites, [{ server: 'remote1', ice: 1, rezzed: 1, advancement: 4,
    attempts: 0, accesses: 0, steals: 0, stolenPoints: 0 }])
  assert(!JSON.stringify(row).includes('offworld_office'))
  move('end-turn')
  move('score')
  assert.deepEqual(summary().opportunities[0].nextCorp,
    { scores: 1, points: 2, servers: ['remote1'], complete: false })
  for (let i = 0; i < 3; i++) move('credit')
  move('end-turn')
  move('credit')
  const { opportunities } = summary()
  assert.equal(opportunities.length, 2)
  assert.equal(opportunities[0].nextCorp?.complete, true)
  assert.deepEqual(opportunities[1].sites, [])
  assert.equal(opportunities[1].nextCorp, null)
})

test('Only ice-protected advanced remotes legal at the first actionable menu qualify', () => {
  const { move, view, summary } = table([
    { ...defended, root: [...defended.root, { id: 'reduced_service', rezzed: true, counters: { power: 4 } }] },
    { id: 'remote2', root: [advanced('offworld_office')] },
    { id: 'remote3', ice: ['palisade'], root: ['offworld_office'] },
  ])
  const run = (a: Action) => a.kind === 'run' && a.server === 'remote1'
  assert(!view().actions.some(run))
  move('credit')
  move('credit')
  move(run) // Now affordable, but too late to change the initial denominator.
  assert.equal(summary().runs.length, 1)
  assert.deepEqual(summary().opportunities.map(r => r.sites), [[]])
})

test('Retries and a later event run count at their own sites without revealing the hidden cards', () => {
  const { move, settle, summary } = table([defended, {
    id: 'remote2', root: [advanced('offworld_office')], ice: [{ id: 'tithe', rezzed: false }],
  }])
  for (let i = 0; i < 2; i++) {
    move(a => a.kind === 'run' && a.server === 'remote1')
    settle()
  }
  move(a => a.kind === 'play' && a.id === 'overclock')
  move(a => a.mode === 'remote2' || a.server === 'remote2')
  settle()
  const { opportunities } = summary()
  assert.equal(opportunities.length, 1)
  const [row] = opportunities
  assert.equal(row.first.server, 'remote1')
  assert.deepEqual(row.sites.map(s => [s.server, s.rezzed, s.attempts, s.accesses, s.steals, s.stolenPoints]),
    [['remote1', 1, 2, 0, 0, 0], ['remote2', 0, 1, 1, 1, 2]])
  assert(!/offworld_office|tithe/.test(JSON.stringify(row)))
})

test('Pinhole Threading can access an eligible remote without running it or stealing its agenda', () => {
  const { move, settle, summary } = table([defended])
  move(a => a.kind === 'play' && a.id === 'pinhole_threading')
  move(a => a.mode === 'hq' || a.server === 'hq')
  settle()
  const { opportunities, runs } = summary()
  assert.equal(runs[0].server, 'hq')
  assert.equal(opportunities[0].first.id, 'pinhole_threading')
  const [site] = opportunities[0].sites
  assert.deepEqual([site.attempts, site.accesses, site.steals], [0, 1, 0])
})

test('A terminal Runner turn is distinct from observing a full scoreless Corp turn', () => {
  const terminal = table([{ id: 'remote1', root: [advanced('urtica_cipher')],
    ice: [{ id: 'palisade', rezzed: false }] }])
  terminal.move(a => a.kind === 'run' && a.server === 'remote1')
  terminal.settle()
  assert.equal(terminal.summary().runs[0].flatline, true)
  assert.equal(terminal.summary().opportunities[0].nextCorp, null)

  const { move, settle, summary } = table([{ ...defended, root: [{ id: 'offworld_office', counters: { advancement: 1 } }] }])
  for (const clicks of [4, 3]) {
    for (let i = 0; i < clicks; i++) move('credit')
    move('end-turn')
    settle()
  }
  assert.deepEqual(summary().opportunities[0].nextCorp, { scores: 0, points: 0, servers: [], complete: true })
})

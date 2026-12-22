/** Run with Bun and the staged d0f8d3714 game directory as the sole argument.
 * Mycoweb fires the other ice's printed row. That ice supplies the install position. */
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Puzzle } from '../../../puzzles/types.ts'
import type { Action, MovePlan } from '../../../types.ts'

const [root, ...extra] = process.argv.slice(2)
assert.ok(root && !extra.length)
const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
const { Match }: typeof import('../../../engine.ts') = await load('engine.ts')
const { puzzleDecks }: typeof import('../../../puzzles/setup.ts') = await load('puzzles/setup.ts')

const cases = ['install', 'layered', 'decline', 'from-archives', 'trash-source', 'no-host', 'end-run'] as const
function trace(name: typeof cases[number], mode: 'full' | 'headless') {
  const inner = name === 'layered' ? ['pup'] : []
  const hosted = name === 'no-host' ? [] : ['chromatophores']
  const puzzle: Puzzle = {
    id: 'borrowed-inward', title: 'Borrowed subroutine', side: 'runner', difficulty: 1,
    art: 'mycoweb', hints: ['', ''], insight: '', target: { kind: 'steal' }, clicks: 4,
    timing: { corp: { manualWindows: true }, runner: { manualWindows: true } },
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 0,
      ...(name === 'from-archives' ? { discard: ['palisade'] } : { hand: ['palisade'] }) },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 1 },
    servers: [
      { id: 'hq', ice: [{ id: 'mycoweb', rezzed: true, hosted: [{ id: 'botulus', counters: { virus: 3 } }] }] },
      { id: 'rd', ice: [...inner, { id: 'bran_1_0', rezzed: true, hosted }] },
    ],
  }
  const decks = puzzleDecks(puzzle)
  const g = new Match(puzzle.id, decks.corp, decks.runner, undefined, puzzle, false, undefined, undefined, mode)
  const site = (id: string) => g.servers.find(s => s.id === id)!.ice
  const web = site('hq')[0], bran = site('rd')[inner.length]
  const menus: string[][] = []
  function move(pick: (a: Action) => boolean, plan?: MovePlan) {
    const side = g.actingSeat, actions = g.project(side).actions
    menus.push([side, ...actions.map(a => a.key)])
    const selected = actions.filter(pick)
    assert.equal(selected.length, 1, name + ': ' + g.decisionState().choice.choose)
    g.apply(side, selected[0].key, plan)
  }
  function pass() {
    for (;;) {
      const actions = g.project(g.actingSeat).actions
      if (actions.length !== 1 || actions[0].kind !== 'continue') return
      assert.ok(menus.length < 32)
      move(a => a.kind === 'continue')
    }
  }
  pass()
  move(a => a.kind === 'run' && a.server === 'hq')
  pass()
  // Reach the 0b0111 mask by spending counters instead of mutating the encounter.
  for (const i of [0, 1, 2])
    move(a => a.id === 'botulus' && a.kind === 'ability', { breakPlan: { ice: web.uid, subs: [i] } })
  pass()
  assert.deepEqual(g.run!.subs.map(s => s.broken), [true, true, true, false])
  assert.deepEqual(g.run!.subs.map(s => s.fired), [false, false, false, true])
  if (name !== 'no-host') {
    assert.equal(g.actingSeat, 'corp')
    move(a => a.kind === 'select' && a.card === bran.uid)
    assert.deepEqual(g.project('corp').actions.map(a => a.mode), [0, 1, 2])
    move(a => a.pickPurpose === 'fireSub' && a.mode === (name === 'end-run' ? 1 : 0))
    if (name !== 'end-run') {
      const offers = g.project('corp').actions
      assert.deepEqual(offers.map(a => a.id ?? a.mode), ['palisade', 'decline'])
      assert.equal(offers[0].serverInstall?.inwardFrom, bran.uid)
      assert.equal(offers[0].serverInstall?.server, 'rd')
      assert.equal(offers[0].installCost, 0)
      move(a => name === 'decline' ? a.mode === 'decline' : a.id === 'palisade')
      if (name !== 'decline') {
        assert.deepEqual(g.project('corp').actions.map(a => a.id ?? a.mode), [...inner, 'bran_1_0', 'decline'])
        move(a => name === 'trash-source' ? a.card === bran.uid : a.mode === 'decline')
      }
    }
  }
  const installed = !['decline', 'no-host', 'end-run'].includes(name)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.hand.some(p => p.id === 'palisade'), !installed)
  assert.deepEqual(site('hq').map(p => p.uid), [web.uid])
  const rd = site('rd').map(p => p.id)
  assert.deepEqual(rd, [...inner, ...(installed ? ['palisade'] : []), ...(name === 'trash-source' ? [] : ['bran_1_0'])])
  if (name === 'end-run') assert.equal(g.run, undefined)
  else {
    assert.equal(g.run?.server, 'hq')
    assert.equal(g.run?.phase, 'movement')
  }
  return { name, rd, menus }
}

const rows = cases.map(name => {
  const full = trace(name, 'full')
  assert.deepEqual(trace(name, 'headless'), full)
  return { name, rd: full.rd, steps: full.menus.length }
})
console.log(JSON.stringify(rows))

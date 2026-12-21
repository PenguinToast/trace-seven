/** Offline compact-9 regression on the separate, current engine.
 * bun --no-env-file --no-install bench/neural/offline/combined_menu.ts MAIN_GAME
 * Use --live-only to compare pre-fix engines unable to restore these positions.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Action, Side } from '../../../types.ts'
import type { Puzzle } from '../../../puzzles/types.ts'
import { checkVisible } from './catalog_preflight.ts'
import { checkFrame, encoder, expanded, profile } from './expanded_catalog.ts'

const [dir, flag, ...other] = process.argv.slice(2)
assert.ok(dir && (!flag || flag === '--live-only') && !other.length)
const root = realpathSync(dir)
const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
const { Match }: typeof import('../../../engine.ts') = await load('engine.ts')
const { findPuzzle }: typeof import('../../../puzzles/index.ts') = await load('puzzles/index.ts')
const { puzzleDecks }: typeof import('../../../puzzles/setup.ts') = await load('puzzles/setup.ts')
const { reopen }: typeof import('../../../tests/engine/restore.ts') = await load('tests/engine/restore.ts')
const ext = expanded(await load('catalog.ts'))
const { policyObservation, RunHistory, words } = await encoder(ext)
const start = findPuzzle('pressure-test')!
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }

function trace(id: string, ice: string, answer: boolean | 'done', mode: 'full' | 'headless' | 'restore') {
  const puzzle: Puzzle = {
    ...start, clicks: 3, rig: [id, 'hippo'], servers: [{ id: 'hq', ice: [ice], root: [] }],
    runner: { ...start.runner, credits: 10 },
  }
  const decks = puzzleDecks(puzzle)
  let g = new Match('selective-break', decks.corp, decks.runner, undefined, puzzle, false, undefined,
    timing, mode === 'headless' ? mode : 'full')
  const previous: Partial<Record<Side, number[]>> = {}
  const history = new RunHistory()
  const rows = []
  const replies: ((a: Action) => boolean)[] = [
    a => a.kind === 'run' && a.server === 'hq',
    a => a.id === id && a.dynamic === 'pump',
  ]
  if (id === 'paperclip') replies.push(a => a.mode === 2)
  replies.push(a => answer === 'done' ? a.mode === 'done' : a.subIndex === 0)
  if (answer !== 'done') replies.push(a => a.answer === answer)

  for (const [i, pick] of replies.entries()) {
    // This fixture contains no other payable abilities. Keep the actor's
    // normal sole-Continue bypass and its two private previous-action rows.
    for (let passes = 0; ; passes++) {
      const side = g.actingSeat, { actions } = g.project(side)
      if (actions.length !== 1 || actions[0].kind !== 'continue') break
      assert.ok(passes < 32)
      g.apply(side, actions[0].key)
    }
    if (i >= 2 && mode === 'restore') g = reopen(g)
    const side = g.actingSeat, v = g.project(side)
    assert.equal(side, 'runner')
    checkVisible(v, ext.map)
    const index = v.actions.findIndex(pick)
    assert.ok(index >= 0)
    const row = policyObservation(v, decks.corp.cards, previous[side], profile, history)
    const packed = words(row)
    checkFrame(packed, side, v.actions.length)
    if (i >= 2) {
      assert.equal(new Set(row.actions.map(a => JSON.stringify(a))).size, v.actions.length)
      if (v.actions[index].subIndex !== undefined || v.actions[index].mode === 'done')
        assert.deepEqual(v.actions.map(a => a.subIndex ?? a.mode), [0, 'done'])
      else if (v.actions[index].answer !== undefined)
        assert.deepEqual(v.actions.map(a => a.answer), [true, false])
      else assert.deepEqual(v.actions.map(a => a.mode), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    }
    rows.push({ keys: v.actions.map(a => a.key), index, packed })
    previous[side] = (row.historyActions ?? row.actions)[index]
    g.apply(side, v.actions[index].key)
  }
  assert.equal(g.runner.credits, id === 'paperclip' ? 8 : 7)
  assert.equal(g.run?.subs[0].by?.id, answer === 'done' ? undefined : id)
  assert.equal(g.run?.ice?.zone, answer === true ? 'discard' : 'installed')
  return rows
}

const digest = createHash('sha256')
let scenarios = 0, frames = 0
for (const [id, ice] of [['mkultra', 'neural_katana'], ['black_orchestra', 'lotus_field'], ['paperclip', 'wall_of_static']]) {
  for (const answer of ['done', false, true] as const) {
    const full = trace(id, ice, answer, 'full')
    assert.deepEqual(trace(id, ice, answer, 'headless'), full)
    if (!flag) assert.deepEqual(trace(id, ice, answer, 'restore'), full)
    for (const row of full) digest.update(row.packed).update(JSON.stringify(row.index))
    frames += full.length
    scenarios++
  }
}
console.log(JSON.stringify({ scenarios, frames, restored: !flag, digest: digest.digest('hex') }))

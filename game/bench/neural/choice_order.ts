/** Replay authenticated compact 9 choices, then compare compact 11 before
 * and after moving distinguishable options. From game/ run
 * bun bench/neural/choice_order.ts .neural/shackleton-e393/0030.json
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { Match } from '../../engine.ts'
import type { Action, Side, View } from '../../types.ts'
import type { Workload } from '../rust/audit.ts'
import { forcedPasses, policyObservation, RunHistory, validProfile, words } from '../rust/tensor.ts'
import { category, perturb, ties } from './choice_equivalence.ts'

// Group by final linked features except the provisional ordinal. Indexed
// subroutines use column 21 for an effect, never an ordinal.
export function partition(moves: Action[], actions: number[][]) {
  const groups = new Map<string, number[]>()
  moves.forEach((a, i) => {
    if (a.kind !== 'choice' || a.subIndex !== undefined) return
    const key = actions[i].slice(0, 21).concat(actions[i].slice(22)).join(',')
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key)!.push(i)
  })
  return [...groups.values()].filter(g => g.length > 1)
}

// Reverse the menu, retaining the relative order of each unresolved group.
export function permutation(size: number, groups: number[][]) {
  const order = Array.from({ length: size }, (_, i) => size - 1 - i)
  for (const g of groups) g.forEach((i, j) => { order[size - 1 - i] = g[g.length - 1 - j] })
  return order
}

function main(path: string) {
  assert(path?.endsWith('.json'))
  const read = (suffix: string) => JSON.parse(readFileSync(path.slice(0, -5) + suffix + '.json', 'utf8'))
  const spec: Workload = read(''), linked = { ...spec, linked_choices: true }
  assert(validProfile(linked) && !spec.linked_choices && !spec.structured_runs)
  const checks = read('.audit').checked, choices: number[][] = read('.choices')
  assert.equal(checks.length, spec.games)
  assert.equal(choices.length, spec.games)
  const stats = { games: spec.games, steps: 0, decisions: 0, voluntary: 0, reordered: 0, reorderedChoices: 0,
    changedMenus: 0, changedRows: 0, changedSelected: 0, changedHistory: 0, effectiveTies: 0 }
  const remaining = { copies: 0, wording: 0, structured: 0, repeated: 0 }
  const removed = { ...remaining }
  const examples: { deal: number; step: number; source?: string }[] = []
  const word = Buffer.alloc(4)
  for (const [deal, transcript] of choices.entries()) {
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined,
      { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
    const hash = createHash('sha256')
    const previous: Partial<Record<Side, number[]>> = {}, newer: typeof previous = {}
    const movedPrevious: typeof previous = {}
    const oldHistory = new RunHistory(), newHistory = new RunHistory(), movedHistory = new RunHistory()
    let view: View | undefined, steps = 0, passes = 0
    for (const choice of transcript) {
      const side = game.actingSeat, v: View = view ?? game.project(side)
      const list = (side === 'corp' ? runner : corp).cards
      const old = policyObservation(v, list, previous[side], spec, oldHistory)
      const packed = words(old)
      const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
      word.writeUInt32LE(bytes.length)
      hash.update(word)
      hash.update(endianness() === 'BE' ? bytes.swap16() : bytes)
      word.writeUInt32LE(choice)
      hash.update(word)
      const row = policyObservation(v, list, newer[side], linked, newHistory)
      const memory = row.historyActions!, original = old.historyActions!
      const changed = previous[side]?.[21] !== newer[side]?.[21]
      if (changed) {
        const before = old.board.find(b => b[1] === 22)!, after = row.board.find(b => b[1] === 22)!
        assert.equal(after[17], newer[side]![21])
        assert.equal(before[17], previous[side]![21])
        before[17] = after[17]
        stats.changedHistory++
      }
      assert.deepEqual(row.state, old.state)
      assert.deepEqual(row.board, old.board)
      if (v.actions.length > 1) stats.voluntary++
      const groups = partition(v.actions, old.actions)
      const ranks = new Map<number, number>()
      for (const g of groups) {
        remaining[category(g.map(i => v.actions[i]))]++
        g.forEach((i, j) => ranks.set(i, j + 1))
      }
      let differences = 0
      v.actions.forEach((a, i) => {
        const rank = a.kind === 'choice' && a.subIndex === undefined ? ranks.get(i) ?? 0 : old.actions[i][21]
        if (rank !== old.actions[i][21]) differences++
        old.actions[i][21] = rank
        const expected = original[i].slice()
        expected[21] = rank
        assert.deepEqual(memory[i], expected)
      })
      assert.deepEqual(row.actions, old.actions)
      if (differences) {
        stats.changedRows += differences
        stats.changedMenus++
        stats.changedSelected += +(original[choice][21] !== memory[choice][21])
        for (const g of partition(v.actions, original)) {
          if (!g.some(i => original[i][21] !== memory[i][21])) continue
          const moves = g.map(i => v.actions[i])
          removed[category(moves)]++
          if (ties('compact9', moves, { board: row.board, actions: g.map(i => row.actions[i]) }).effective.length)
            stats.effectiveTies++
          if (examples.length < 5) examples.push({ deal, step: steps, source: moves[0].accessSource })
        }
      }
      // Advance an independent trajectory under both perturbations.
      // Forget presentation strings and offsets but retain the seat's typed evidence.
      const order = permutation(v.actions.length, groups)
      if (order.some((i, j) => i !== j)) {
        stats.reordered++
        if (v.actions.some(a => a.kind === 'choice')) stats.reorderedChoices++
      }
      const alternate = perturb(v)
      const moved = policyObservation({ ...alternate, actions: order.map(i => alternate.actions[i]) },
        list, movedPrevious[side], linked, movedHistory)
      assert.deepEqual(moved.state, row.state)
      assert.deepEqual(moved.board, row.board)
      assert.deepEqual(moved.actions, order.map(i => row.actions[i]))
      assert.deepEqual(moved.historyActions, order.map(i => memory[i]))
      movedPrevious[side] = moved.historyActions![order.indexOf(choice)]
      previous[side] = original[choice]
      newer[side] = memory[choice]
      game.apply(side, v.actions[choice].key)
      const next = forcedPasses(game, ++steps, true)
      steps += next.passes
      passes += next.passes
      view = next.view
    }
    assert.deepEqual({ deal, steps, winner: game.winner, passes, digest: hash.digest('hex') }, checks[deal])
    stats.steps += steps
    stats.decisions += transcript.length
  }
  console.log(JSON.stringify({ ...stats, remaining, removed, examples }))
}

if (import.meta.main) main(process.argv[2])

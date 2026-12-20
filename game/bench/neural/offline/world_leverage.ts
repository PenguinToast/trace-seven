/** E621. Reconstruct every proposal on the SAME verified choices, with no true labels. */
import { createHash } from 'node:crypto'
import { readFileSync, writeSync } from 'node:fs'
import { endianness } from 'node:os'
import { observeDecision, rememberAction, type Memory } from '../../../ai/memory.ts'
import { Match } from '../../../engine.ts'
import type { Side } from '../../../types.ts'
import type { Workload } from '../../rust/audit.ts'
import { RunHistory, forcedPasses, policyObservation, words } from '../../rust/tensor.ts'
import { describe, hypothesis, updateAges } from '../hypotheses.ts'
import { attack } from '../planning.ts'
import { observeStack, type StackMemory } from '../stackMemory.ts'
import { seatEvidence, worlds } from '../worlds.ts'
import { loadModel, score } from '../generative.ts'
import { drawWorlds } from '../resample.ts'
import { leaves } from '../refine.ts'

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const [path, input, generator] = process.argv.slice(2)
const read = (name: string) => JSON.parse(readFileSync(path + name + '.json', 'utf8'))
const spec: Workload = read('')
const moves: number[][] = read('.choices')
const { checked } = read('.audit')
const roots: Record<number, [Side, number | [number, number]][]> = JSON.parse(readFileSync(input, 'utf8'))
const model = loadModel(generator)

function replay(deal: number) {
  const [corp, runner] = spec.pairs[deal]
  const id = spec.seed + '/' + deal
  const game = new Match(id, corp, runner, undefined, undefined, false, corp.format, timing, 'headless')
  const lists = { corp: runner.cards, runner: corp.cards }
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const ages = { corp: new Map<string, number>(), runner: new Map<string, number>() }
  const stacks: Partial<Record<Side, StackMemory>> = {}
  const previous: Partial<Record<Side, number[]>> = {}
  const history = new RunHistory()
  const tried: Partial<Record<Side, number>> = {}
  const windows = { corp: 0, runner: 0 }
  const rows: string[] = []
  const hash = createHash('sha256')
  const word = Buffer.allocUnsafe(4)
  let steps = 0, passes = 0
  if (roots[deal].length !== moves[deal].length) throw Error('Wrong decision count')
  for (const [index, choice] of moves[deal].entries()) {
    const side = game.actingSeat, list = lists[side]
    const v = seatEvidence(game, game.project(side))
    const action = v.actions[choice]
    const [seat, candidates] = roots[deal][index]
    if (game.winner || !action || seat !== side || Array.isArray(candidates) !== (v.actions.length > 1))
      throw Error('Unmatched decision ' + id)
    const obs = policyObservation(v, list, previous[side], spec, history)
    const packed = words(obs)
    const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
    word.writeUInt32LE(bytes.length)
    hash.update(word).update(endianness() === 'BE' ? bytes.swap16() : bytes)
    word.writeUInt32LE(choice)
    hash.update(word)
    previous[side] = (obs.historyActions ?? obs.actions)[choice]
    const x = observeDecision(v, 'hard', memory[side], list)
    const stack = stacks[side] = observeStack(v, stacks[side])
    updateAges(x, ages[side])
    if (Array.isArray(candidates) && v.phase === 'action' && v.active === side && !v.run && tried[side] !== v.turn) {
      tried[side] = v.turn
      const [i, j] = candidates
      const a = v.actions[i], b = v.actions[j]
      if (!a || !b || i === j) throw Error('Illegal candidate')
      const d = describe(x, list, ages[side], stack)
      const pool = worlds(x, list, 8, 8 * deal, stack)
      const root = { deal, index, side, window: ++windows[side], kind: attack(a) ? 'run' : a.kind,
        zones: [...new Set(d.slots.map(s => s[0] <= 2
          ? (s[0] === 1 ? 'ice' : s[8] ? 'remote' : 'central') + (s[5] ? '-older' : '-new')
          : s[0] === 3 ? (side === 'corp' ? 'grip' : 'hq') : s[0] === 4 ? 'rd' : 'stack'))] }
      if (pool.length < 2 || !d.slots.length) rows.push(JSON.stringify(root))
      else {
        const weights = score(model, d, pool.map(w => hypothesis(x, w, d)))
        const key = deal + '/' + side + '/' + v.turn
        const legal = drawWorlds(weights.map(() => 0), 2, key)
        const learned = drawWorlds(weights, 2, key)
        const pairs = pool.map(w => leaves(x, [w], [a, b], () => {
          throw Error('Expected compact 9 critic')
        }, history).pairs[0] ?? null)
        rows.push(JSON.stringify({ ...root, weights, legal, learned, pairs }))
      }
    }
    rememberAction(x, action, memory[side])
    game.apply(side, action.key)
    const next = forcedPasses(game, ++steps, true, history)
    steps += next.passes
    passes += next.passes
  }
  const receipt = { deal, steps, passes, winner: game.winner, digest: hash.digest('hex') }
  if (!game.winner || Object.entries(receipt).some(([k, value]) => checked[deal][k] !== value))
    throw Error('Replay did not authenticate ' + id)
  // Write after the full trajectory checks out. Pipes may take partial writes.
  const data = Buffer.from([...rows, JSON.stringify({ receipt, windows }), ''].join('\n'))
  for (let offset = 0; offset < data.length;) offset += writeSync(1, data, offset, data.length - offset)
}

for (const key of Object.keys(roots)) replay(Number(key))

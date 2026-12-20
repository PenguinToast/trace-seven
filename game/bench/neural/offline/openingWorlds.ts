/** E614. Label authenticated Scratch games offline, with no policy or game updates. */
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { observeDecision, rememberAction, type Memory } from '../../../ai/memory.ts'
import { Match } from '../../../engine.ts'
import type { Side } from '../../../types.ts'
import type { Workload } from '../../rust/audit.ts'
import { RunHistory, forcedPasses, policyObservation, words } from '../../rust/tensor.ts'
import { describe, hypothesis, truth, updateAges } from '../hypotheses.ts'
import { attack } from '../planning.ts'
import { observeStack, type StackMemory } from '../stackMemory.ts'
import { seatEvidence, worlds } from '../worlds.ts'

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const proposals = 8

function replay(spec: Workload, deal: number, choices: number[]) {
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
  const rows: string[] = []
  const hash = createHash('sha256')
  const word = Buffer.allocUnsafe(4)
  let steps = 0, passes = 0, unavailable = 0, inconsistent = 0
  for (const choice of choices) {
    const side = game.actingSeat, list = lists[side]
    const v = seatEvidence(game, game.project(side))
    const action = v.actions[choice]
    if (!action || game.winner) throw Error('Invalid move in ' + id)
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
    if (v.phase === 'action' && v.active === side && !v.run && v.actions.length > 1 && tried[side] !== v.turn) {
      tried[side] = v.turn
      const d = describe(x, list, ages[side], stack)
      const pool = worlds(x, list, proposals, proposals * deal, stack)
      if (!d.slots.length || pool.length !== proposals) unavailable++
      else {
        // Finish every hypothetical allocation before extracting any labels.
        const alternatives = pool.map(w => hypothesis(x, w, d))
        const actual = truth(x, game, d)
        if (!actual) inconsistent++
        else rows.push(JSON.stringify({ game: id, decision: attack(action) ? 'run' : action.kind,
          ...d, truth: actual, alternatives }) + '\n')
      }
    }
    rememberAction(x, action, memory[side])
    game.apply(side, action.key)
    const next = forcedPasses(game, ++steps, true, history)
    steps += next.passes
    passes += next.passes
  }
  if (!game.winner) throw Error('Incomplete game ' + id)
  return { receipt: { deal, steps, passes, winner: game.winner, digest: hash.digest('hex') },
    rows, unavailable, inconsistent }
}

const [path, out] = process.argv.slice(2)
const read = (name: string) => JSON.parse(readFileSync(path + name + '.json', 'utf8'))
const spec: Workload = read('')
const moves: number[][] = read('.choices')
const { checked } = read('.audit')
if (!spec.forced_passes || !spec.current_links || spec.structured_runs || spec.linked_choices ||
    spec.games !== spec.pairs.length || moves.length !== spec.games || checked.length !== spec.games)
  throw Error('Expected a complete manual compact 9-pass tape')
const stats = { games: 0, proposals, observations: 0, unavailable: 0, inconsistent: 0, steps: 0 }
writeFileSync(out, '', { flag: 'wx' })
for (const [deal, pair] of spec.pairs.entries()) {
  if (!['standard', 'open'].includes(pair[0].format)) continue
  const result = replay(spec, deal, moves[deal])
  const expected = checked[deal]
  for (const [key, value] of Object.entries(result.receipt))
    if (expected[key] !== value) throw Error('Changed ' + key + ' on deal ' + deal)
  writeFileSync(out, result.rows.join(''), { flag: 'a' })
  stats.games++
  stats.observations += result.rows.length
  stats.unavailable += result.unavailable
  stats.inconsistent += result.inconsistent
  stats.steps += result.receipt.steps
}
console.log(JSON.stringify(stats))

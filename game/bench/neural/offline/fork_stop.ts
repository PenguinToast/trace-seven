/** E1340. Verify a paired training target through the first two-round
 * bootstrap observation or a true earlier terminal. A bootstrap receipt
 * is never a completed game. Only accepts manual, forced-pass workloads.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import { auditor, type Workload } from '../../rust/audit.ts'
import { RunHistory, forcedPasses, policyObservation, auditPacker, words, POLICY_LIMIT } from '../../rust/tensor.ts'

type Cut = {
  deal: number
  root: number
  opening: string
  move: number
  choices: number[]
  digest: string
  end: Side | 'bootstrap'
  steps?: number
  passes?: number
}
const manual = { corp: { manualWindows: true }, runner: { manualWindows: true } }

export function referee(spec: Workload, compact = false, report = false) {
  auditor(spec) // Validate the policy profile, registrations and matchups once.
  assert.ok(spec.forced_passes && endianness() === 'LE')
  return ({ deal, root, opening, move, choices, digest, end, steps: total, passes: forced }: Cut) => {
    assert.ok(Number.isSafeInteger(deal) && deal >= 0 && deal < spec.games)
    assert.ok(Array.isArray(choices) && choices.length <= POLICY_LIMIT &&
      Number.isSafeInteger(root) && root >= 0 && root < choices.length && choices[root] === move)
    // An early menu disagreement must never mask a malformed suffix.
    assert.ok(choices.every(x => Number.isSafeInteger(x) && x >= 0 && x < 32768))
    assert.ok(typeof opening === 'string' && /^[0-9a-f]{64}$/.test(opening) &&
      typeof digest === 'string' && /^[0-9a-f]{64}$/.test(digest))
    assert.ok(end === 'corp' || end === 'runner' || end === 'bootstrap')
    // The original fixed-action fixture omits both counts. Only complete,
    // independently framed native cuts may request a replay.
    if (report || total !== undefined || forced !== undefined)
      assert.ok(typeof total === 'number' && Number.isSafeInteger(total) && total <= POLICY_LIMIT &&
        typeof forced === 'number' && Number.isSafeInteger(forced) && forced >= 0 &&
        total - forced === choices.length && (end !== 'bootstrap' || total < POLICY_LIMIT))
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined, manual, 'headless')
    const previous: Partial<Record<Side, number[]>> = {}
    const history = spec.run_history ? new RunHistory(spec.structured_runs) : undefined
    // Registration prefixes are local to this match, seat and immutable list.
    const pack = compact ? {
      corp: auditPacker(runner.cards, spec, history),
      runner: auditPacker(corp.cards, spec, history),
    } : undefined
    const hash = createHash('sha256')
    const word = Buffer.allocUnsafe(4)
    let view: View | undefined
    let horizon = Infinity, steps = 0, passes = 0, tick = 0
    function mismatch() {
      // The full opening, including the alternate choice, must have passed.
      assert.ok(report && tick > root, 'Fork transcript disagreement')
      return { deal, mismatch: true, step: steps }
    }
    function finish(actual: Cut['end']) {
      if (end !== actual || tick !== choices.length || digest !== hash.digest('hex') ||
          (total !== undefined && (steps !== total || passes !== forced))) return mismatch()
      return { deal, root, end, steps, passes, tick, digest }
    }
    while (!game.winner) {
      assert.ok(steps < POLICY_LIMIT)
      const side = game.actingSeat
      const v: View = view ?? game.project(side)
      const opponent = side === 'runner' ? corp : runner
      const choice = choices[tick]
      if (tick < choices.length && choice >= v.actions.length) return mismatch()
      // A bootstrap has a visible legal menu but no action. Use a valid slot
      // to build the observation and discard its history entry at the cutoff.
      const slot = tick === choices.length ? 0 : choice
      let data: Int16Array, selected: number[]
      if (pack) {
        const result = pack[side](v, previous[side], slot)
        data = result.packed
        selected = result.selected
      } else {
        const row = policyObservation(v, opponent.cards, previous[side], spec, history)
        data = words(row)
        selected = (row.historyActions ?? row.actions)[slot]
      }
      const bytes = Buffer.from(data.buffer, data.byteOffset, data.byteLength)
      word.writeUInt32LE(bytes.length)
      hash.update(word)
      hash.update(bytes)
      const main = side === 'runner' && data[1] > 1 && data[4] === 1 && data[5] === 1 &&
        data[7] === 2 && data[8] === 0 && data[18] > 0 && data[28] === 0
      if (tick === root) {
        assert.ok(main && opening === hash.copy().digest('hex'))
        horizon = data[6] + 2
      } else if (main && data[6] >= horizon) {
        // Include the exact legal inputs. There is no action at the bootstrap.
        return finish('bootstrap')
      }
      if (tick === choices.length) return mismatch()
      word.writeUInt32LE(choice)
      hash.update(word)
      previous[side] = selected
      game.apply(side, v.actions[choice].key)
      history?.afterStep(game)
      steps++
      const next = forcedPasses(game, steps, compact, history)
      steps += next.passes
      passes += next.passes
      view = next.view
      tick++
    }
    return finish(game.winner)
  }
}

if (import.meta.main) {
  const [input, proof] = process.argv.slice(2)
  const verify = referee(JSON.parse(readFileSync(input, 'utf8')))
  const cuts: Cut[] = JSON.parse(readFileSync(proof, 'utf8'))
  assert.ok(cuts.length > 0)
  const checked = cuts.map(verify)
  const sample = cuts.find(x => x.end === 'bootstrap')
  assert.ok(sample)
  assert.throws(() => verify({ ...sample, opening: '0'.repeat(64) }))
  assert.throws(() => verify({ ...sample, digest: '0'.repeat(64) }))
  assert.throws(() => verify({ ...sample, choices: sample.choices.slice(0, -1) }))
  assert.throws(() => verify({ ...sample, choices: [...sample.choices, 0] }))
  assert.throws(() => verify({ ...sample, end: 'runner' }))
  process.stdout.write(JSON.stringify(checked))
}

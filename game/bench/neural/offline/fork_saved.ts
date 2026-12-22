/** E1457. Offline CPU check only. No messages, hidden state or receipts
 * leave this referee. The archived ordinary receipt has to match in full
 * before checking the alternative, even if the common prefix matches. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import { reopen } from '../../../tests/engine/restore.ts'
import { type Workload, type auditor } from '../../rust/audit.ts'
import { RunHistory, forcedPasses, auditPacker, POLICY_LIMIT } from '../../rust/tensor.ts'
import { begin, type ReplayPoint } from './fork_session.ts'
import { referee } from './fork_stop.ts'

type Cut = Required<Parameters<ReturnType<typeof referee>>[0]>
type Receipt = ReturnType<ReturnType<typeof auditor>>
type Fixture = { spec: Workload, ordinary: number[][], checked: Receipt[], cuts: Cut[] }
const manual = { corp: { manualWindows: true }, runner: { manualWindows: true } }

function ordinaryReplay(spec: Workload, choices: number[], receipt: Receipt, root?: number) {
  const { deal } = receipt
  const [corp, runner] = spec.pairs[deal % spec.pairs.length]
  const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, manual, 'headless')
  const previous: Partial<Record<Side, number[]>> = {}
  const history = spec.run_history ? new RunHistory(spec.structured_runs) : undefined
  const pack = { corp: auditPacker(runner.cards, spec, history), runner: auditPacker(corp.cards, spec, history) }
  const hash = createHash('sha256')
  const word = Buffer.allocUnsafe(4)
  let steps = 0, passes = 0, capture = 0
  let saved: ReplayPoint | undefined, view: View | undefined
  for (const [tick, choice] of choices.entries()) {
    assert.ok(!game.winner && steps < POLICY_LIMIT)
    if (tick === root) {
      // Before packing the menu, choosing an action or advancing the RNG.
      // The saved branch has its own maps, sets, actions and partial hash.
      const start = performance.now()
      saved = {
        spec, deal, steps, passes, prefix: choices.slice(0, tick), hash: hash.copy(),
        game: Object.assign(reopen(game), { headless: true as const }),
        history: history && Object.assign(new RunHistory(spec.structured_runs), structuredClone(history)),
        previous: structuredClone(previous),
      }
      capture = performance.now() - start
    }
    const side = game.actingSeat
    const v: View = view ?? game.project(side)
    assert.ok(Number.isSafeInteger(choice) && choice >= 0 && choice < v.actions.length)
    const { packed: x, selected } = pack[side](v, previous[side], choice)
    word.writeUInt32LE(x.byteLength)
    hash.update(word).update(Buffer.from(x.buffer, x.byteOffset, x.byteLength))
    word.writeUInt32LE(choice)
    hash.update(word)
    previous[side] = selected
    game.apply(side, v.actions[choice].key)
    history?.afterStep(game)
    const next = forcedPasses(game, ++steps, true, history)
    steps += next.passes
    passes += next.passes
    view = next.view
  }
  assert.ok(game.winner)
  assert.deepEqual({ deal, digest: hash.digest('hex'), steps, passes, winner: game.winner }, receipt)
  return { saved, capture }
}

function benchmark({ spec, ordinary, checked, cuts }: Fixture) {
  const fresh = referee(spec, true)
  const receipts = new Map(checked.map(c => [c.deal, c]))
  const forks = new Map(cuts.map(c => [c.deal, c]))
  assert.equal(receipts.size, spec.games)
  assert.equal(ordinary.length, spec.games)
  assert.equal(forks.size, cuts.length)
  const rejected: number[] = []
  const timings = { ordinary_ms: 0, capture_ms: 0, resume_ms: 0, fresh_ms: 0 }
  let matched = 0, terminals = 0, skipped = 0, later = 0
  for (const [deal, choices] of ordinary.entries()) {
    const receipt = receipts.get(deal)
    assert.ok(receipt)
    const cut = forks.get(deal)
    const start = performance.now()
    const { saved, capture } = ordinaryReplay(spec, choices, receipt, cut?.root)
    timings.ordinary_ms += performance.now() - start - capture
    timings.capture_ms += capture
    if (!cut) continue
    assert.ok(saved)
    const { root, opening, move } = cut
    const prefix = { deal, opening, choices: cut.choices.slice(0, root + 1) }
    if (saved.prefix.some((n, i) => n !== prefix.choices[i])) {
      assert.throws(() => begin(spec, prefix, false, saved), /Unrelated or stale opening/)
      fresh(cut) // Valid in isolation only. Never pair with this ordinary game.
      rejected.push(deal)
      continue
    }
    assert.notEqual(move, choices[root])
    if (!matched) {
      assert.throws(() => begin({ ...spec }, prefix, false, saved), /Unrelated or stale opening/)
      assert.throws(() => begin(spec, { ...prefix, deal: (deal + 1) % spec.games }, false, saved),
        /Unrelated or stale opening/)
    }
    function measure<K>(key: 'fresh_ms' | 'resume_ms', run: () => K) {
      const t = performance.now()
      const result = run()
      timings[key] += performance.now() - t
      return result
    }
    const control = () => measure('fresh_ms', () => fresh(cut))
    const trial = () => measure('resume_ms', () => begin(spec, prefix, false, saved)(cut))
    const [a, b] = matched % 2 ? [trial(), control()] : [control(), trial()]
    assert.deepEqual(a, b)
    if (!matched) assert.throws(() => begin(spec, prefix, false, saved), /Unrelated or stale opening/)
    matched++
    skipped += root
    later += cut.choices.length - root
    if (cut.end !== 'bootstrap') terminals++
  }
  assert.equal(matched + rejected.length, cuts.length)
  return { games: ordinary.length, matched, rejected, terminals, skipped, later, ...timings }
}

if (import.meta.main) console.log(JSON.stringify(benchmark(JSON.parse(readFileSync(0, 'utf8')))))

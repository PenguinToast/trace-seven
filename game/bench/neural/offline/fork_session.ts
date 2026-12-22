/** E1401. Persistent, independent two-round replay. The worker receives
 * only a registration schedule and chosen ordinals. Nothing it computes
 * during an opening goes to the policy. Keep E1340 as the serial oracle.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, readSync, writeFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { isAbsolute } from 'node:path'
import { StringDecoder } from 'node:string_decoder'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import { auditor, type Workload } from '../../rust/audit.ts'
import { RunHistory, forcedPasses, auditPacker, POLICY_LIMIT } from '../../rust/tensor.ts'
import { referee } from './fork_stop.ts'

type Cut = Required<Parameters<ReturnType<typeof referee>>[0]>
type Attempt = Omit<Cut, 'end'> & { end: Cut['end'] | 'retired' }
type Prefix = Pick<Cut, 'deal' | 'choices' | 'opening'>
const manual = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const digest = (s: string) => typeof s === 'string' && /^[0-9a-f]{64}$/.test(s)
const valid = (a: number[]) => Array.isArray(a) && a.length > 0 && a.length <= POLICY_LIMIT &&
  a.every(n => Number.isSafeInteger(n) && n >= 0 && n < 32768)

// E1457. Only the offline referee can provide an in-process snapshot.
// No part of the worker protocol accepts or returns it.
export type ReplayPoint = {
  spec: Workload
  deal: number
  prefix: number[]
  game: Match
  previous: Partial<Record<Side, number[]>>
  history?: RunHistory
  hash: ReturnType<typeof createHash>
  steps: number
  passes: number
}
const consumed = new WeakSet<ReplayPoint>()

// Suspend only after actually applying the alternative and its forced
// passes. Keep the match, both private histories and rolling digest in TS.
export function begin(spec: Workload, prefix: Prefix, report: boolean, saved?: ReplayPoint) {
  const { deal, choices: known, opening } = prefix
  assert.ok(Number.isSafeInteger(deal) && deal >= 0 && deal < spec.games && digest(opening) && valid(known))
  const root = known.length - 1
  const [corp, runner] = spec.pairs[deal % spec.pairs.length]
  if (saved) {
    assert.ok(!consumed.has(saved) && saved.spec === spec && saved.deal === deal &&
      saved.steps - saved.passes === root && saved.prefix.length === root &&
      saved.prefix.every((x, i) => known[i] === x), 'Unrelated or stale opening')
    consumed.add(saved)
  }
  const game = saved?.game ?? new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, manual, 'headless')
  const history = saved ? saved.history : spec.run_history ? new RunHistory(spec.structured_runs) : undefined
  const pack = { corp: auditPacker(runner.cards, spec, history), runner: auditPacker(corp.cards, spec, history) }
  const previous: Partial<Record<Side, number[]>> = saved?.previous ?? {}
  const hash = saved?.hash ?? createHash('sha256')
  const word = Buffer.allocUnsafe(4)
  let view: View | undefined
  let horizon = Infinity, steps = saved?.steps ?? 0, passes = saved?.passes ?? 0, tick = saved ? root : 0

  function advance(choices: number[]): Cut['end'] | 'dispute' | 'ready' {
    while (!game.winner) {
      assert.ok(steps < POLICY_LIMIT)
      const side = game.actingSeat
      const v: View = view ?? game.project(side)
      const choice = choices[tick] ?? 0
      if (choice >= v.actions.length) return 'dispute'
      const { packed: x, selected } = pack[side](v, previous[side], choice)
      word.writeUInt32LE(x.byteLength)
      hash.update(word).update(Buffer.from(x.buffer, x.byteOffset, x.byteLength))
      const main = side === 'runner' && x[1] > 1 && x[4] === 1 && x[5] === 1 &&
        x[7] === 2 && x[8] === 0 && x[18] > 0 && x[28] === 0
      if (tick === root) {
        assert.ok(main && opening === hash.copy().digest('hex'))
        horizon = x[6] + 2
      } else if (main && x[6] >= horizon) {
        return 'bootstrap' // hash the final menu, never play it
      }
      if (tick === choices.length) return 'dispute'
      word.writeUInt32LE(choice)
      hash.update(word)
      previous[side] = selected
      game.apply(side, v.actions[choice].key)
      history?.afterStep(game)
      const next = forcedPasses(game, ++steps, true, history)
      steps += next.passes
      passes += next.passes
      view = next.view
      if (++tick === known.length) return 'ready'
    }
    return game.winner
  }
  assert.equal(advance(known), 'ready')
  return (c: Attempt) => {
    assert.ok(c.deal === deal && c.root === root && c.opening === opening && c.move === known[root] &&
      valid(c.choices) && known.every((x, i) => c.choices[i] === x))
    if (report && c.end === 'retired') return null // discarded, never an acceptance
    assert.ok(digest(c.digest) && ['corp', 'runner', 'bootstrap'].includes(c.end) &&
      Number.isSafeInteger(c.steps) && c.steps <= POLICY_LIMIT && (c.end !== 'bootstrap' || c.steps < POLICY_LIMIT) &&
      Number.isSafeInteger(c.passes) && c.passes >= 0 && c.steps - c.passes === c.choices.length)
    const end = advance(c.choices)
    if (end !== c.end || tick !== c.choices.length || steps !== c.steps || passes !== c.passes ||
        hash.digest('hex') !== c.digest) {
      assert.ok(report && tick > root, 'Fork transcript disagreement')
      return { deal, mismatch: true, step: steps }
    }
    return { deal, root, end, steps, passes, tick, digest: c.digest }
  }
}

type Message = { generation: number, op: 'finish', batch: Attempt[] } | {
  generation: number, path: string, schedule: string, report: boolean
} & ({ op: 'whole', batch: Cut[] } | { op: 'begin', batch: Prefix[] })

let generation = 0
let pending: ReturnType<typeof begin>[] | undefined

function handle(m: Message) {
  assert.ok(Array.isArray(m.batch) && m.batch.every((c, i) => !i || c.deal > m.batch[i - 1].deal))
  if (m.op === 'finish') {
    assert.ok(pending && generation === m.generation && m.batch.length === pending.length)
    const checks = pending
    pending = undefined
    return m.batch.map((cut, i) => checks[i](cut))
  }
  assert.ok(!pending && m.generation === generation + 1 && typeof m.report === 'boolean' && isAbsolute(m.path))
  generation++
  const raw = readFileSync(m.path)
  assert.equal(createHash('sha256').update(raw).digest('hex'), m.schedule)
  const spec: Workload = JSON.parse(raw.toString('utf8'))
  if (m.op === 'whole') return m.batch.map(referee(spec, true, m.report))
  assert.equal(m.op, 'begin')
  auditor(spec)
  assert.ok(spec.forced_passes && endianness() === 'LE')
  pending = m.batch.map(p => begin(spec, p, m.report))
  return pending.length
}

if (import.meta.main) {
  const decoder = new StringDecoder('utf8')
  const chunk = Buffer.allocUnsafe(65536)
  let rest = ''
  for (;;) {
    const n = readSync(0, chunk, 0, chunk.length, null)
    if (!n) break
    const lines = (rest + decoder.write(chunk.subarray(0, n))).split('\n')
    rest = lines.pop()!
    for (const line of lines) {
      const m: Message = JSON.parse(line)
      const result = handle(m)
      writeFileSync(1, JSON.stringify({ generation, op: m.op, result }) + '\n')
    }
  }
  assert.ok(!(rest + decoder.end()) && !pending, 'Incomplete fork replay')
}

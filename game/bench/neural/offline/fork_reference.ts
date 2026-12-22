/** Play only replacement two-round continuations on the reference engine.
 * Each opening is replayed before any policy input is released. Independently
 * replay the complete replacement in fork_verify.ts before crediting it.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync, readSync, writeSync } from 'node:fs'
import { endianness } from 'node:os'
import { Match } from '../../../engine.ts'
import type { Side, View } from '../../../types.ts'
import { auditor, type Workload } from '../../rust/audit.ts'
import { POLICY_LIMIT, RunHistory, forcedPasses, policyObservation, words } from '../../rust/tensor.ts'

type Prefix = { deal: number; opening: string; choices: number[] }
const manual = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const u32 = (...items: number[]) => Buffer.from(Uint32Array.from(items).buffer)
const spec: Workload = JSON.parse(readFileSync(process.argv[2], 'utf8'))
auditor(spec)
assert.ok(spec.forced_passes && endianness() === 'LE')

function start({ deal, opening, choices }: Prefix) {
  assert.ok(Number.isSafeInteger(deal) && deal >= 0 && deal < spec.games)
  assert.ok(Array.isArray(choices) && choices.length && choices.length <= POLICY_LIMIT)
  const [corp, runner] = spec.pairs[deal % spec.pairs.length]
  const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, manual, 'headless')
  const history = spec.run_history ? new RunHistory(spec.structured_runs) : undefined
  const previous: Partial<Record<Side, number[]>> = {}
  const hash = createHash('sha256')
  let steps = 0, passes = 0, horizon = Infinity
  let view: View | undefined
  function observe() {
    assert.ok(!game.winner && steps < POLICY_LIMIT)
    const side = game.actingSeat
    const v = view ?? game.project(side)
    const other = side === 'runner' ? corp : runner
    const row = policyObservation(v, other.cards, previous[side], spec, history)
    const data = words(row)
    const bytes = Buffer.from(data.buffer, data.byteOffset, data.byteLength)
    hash.update(u32(bytes.length)).update(bytes)
    const main = side === 'runner' && data[1] > 1 && data[4] === 1 && data[5] === 1 &&
      data[7] === 2 && data[8] === 0 && data[18] > 0 && data[28] === 0
    function apply(index: number) {
      assert.ok(Number.isSafeInteger(index) && index >= 0 && index < v.actions.length)
      hash.update(u32(index))
      previous[side] = (row.historyActions ?? row.actions)[index]
      game.apply(side, v.actions[index].key)
      history?.afterStep(game)
      const next = forcedPasses(game, ++steps, false, history)
      steps += next.passes
      passes += next.passes
      view = next.view
    }
    return { bytes, apply, main, turn: data[6] }
  }
  for (const [i, choice] of choices.entries()) {
    const current = observe()
    if (i === choices.length - 1) {
      assert.ok(current.main && opening === hash.copy().digest('hex'))
      horizon = current.turn + 2
    }
    current.apply(choice)
  }
  return (rows: Buffer[], done: Buffer[]) => {
    if (!game.winner) {
      const current = observe()
      rows.push(u32(deal, current.bytes.length / 2), current.bytes)
      if (!current.main || current.turn < horizon) return current.apply
    }
    const outcome = game.winner ? Number(game.winner === 'runner') : 2
    done.push(u32(deal, outcome, steps, passes), hash.digest())
    return undefined
  }
}

const list: Prefix[] = JSON.parse(readFileSync(process.argv[3], 'utf8'))
assert.ok(Array.isArray(list) && list.length > 0 && list.length <= 65536 &&
  list.every(({ deal }, i) => !i || deal > list[i - 1].deal))
let active = list.map(start)
while (active.length) {
  const rows: Buffer[] = [], done: Buffer[] = []
  const dispatch: ((choice: number) => void)[] = []
  active = active.filter(step => {
    const apply = step(rows, done)
    if (apply) dispatch.push(apply)
    return !!apply
  })
  const packet = Buffer.concat([u32(0x37544601, 0, rows.length / 2, done.length / 2), ...done, ...rows])
  packet.writeUInt32LE(packet.length - 16, 4)
  for (let offset = 0; offset < packet.length;) {
    const n = writeSync(1, packet, offset, packet.length - offset)
    assert.ok(n > 0)
    offset += n
  }
  const replies = Buffer.allocUnsafe(4 * dispatch.length)
  for (let offset = 0; offset < replies.length;) {
    const n = readSync(0, replies, offset, replies.length - offset, null)
    assert.ok(n > 0)
    offset += n
  }
  dispatch.forEach((apply, i) => apply(replies.readUInt32LE(4 * i)))
}

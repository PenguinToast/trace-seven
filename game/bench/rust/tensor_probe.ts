/** Compare every player tensor and terminal from the native pipe with a
 * headless TS Match. The optional choices file is an array of per-deal
 * arrays of indices, never an input to either player. */
import { spawn } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import type { Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Side, View } from '../../types.ts'
import { randomChoice } from './oracle.ts'
import { policyMagic, policyObservation, forcedPasses, RunHistory, words, type PolicyProfile } from './tensor.ts'

const { values: { exe, workload, choices } } = parseArgs({ options: {
  exe: { type: 'string', default: 'bench/rust/target/release/trace7-sim.exe' },
  workload: { type: 'string' }, choices: { type: 'string' },
} })
if (!workload) throw Error('Expected --workload PATH')
const spec: PolicyProfile & { seed: string; games: number; pairs: [Deck, Deck][] } = JSON.parse(readFileSync(workload, 'utf8'))
const magic = policyMagic(spec)
const replay: number[][] | undefined = choices ? JSON.parse(readFileSync(choices, 'utf8')) : undefined
if (replay && replay.length !== spec.games) throw Error('Incomplete choice schedule')
const active = new Map<number, { game: Match; step: number; passes: number; view?: View; history?: RunHistory;
  previous: Partial<Record<Side, number[]>> }>()
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
let started = 0, finished = 0, steps = 0, decisions = 0, options = 0, different = 0
let bypassed = 0
const errors = new Map<string, number>()
const worker = spawn(exe, ['policy', workload], { stdio: ['pipe', 'pipe', 'inherit'] })
const done = new Promise(resolve => worker.on('exit', resolve))
let pending = Buffer.alloc(0)
let final = false
function frame(bytes: Buffer) {
  if (final || bytes.readUInt32LE(0) !== magic) throw Error('Bad frame header')
  const n = bytes.readUInt32LE(8), count = bytes.readUInt32LE(12)
  let pos = 16
  for (let i = 0; i < count; i++, pos += spec.forced_passes ? 16 : 12) {
    const id = bytes.readUInt32LE(pos)
    const current = active.get(id)
    const winner = ['corp', 'runner'][bytes.readUInt32LE(pos + 4)]
    if (!current || !winner || current.game.winner !== winner || current.step !== bytes.readUInt32LE(pos + 8) ||
      (spec.forced_passes && current.passes !== bytes.readUInt32LE(pos + 12)) ||
      (replay && replay[id].length !== current.step - current.passes)) throw Error('Wrong terminal for deal ' + id)
    active.delete(id)
    finished++
  }
  const answers = Buffer.alloc(4 * n)
  for (let i = 0; i < n; i++) {
    const id = bytes.readUInt32LE(pos), size = bytes.readUInt32LE(pos + 4)
    pos += 8
    const [corp, runner] = spec.pairs[id % spec.pairs.length]
    const seed = spec.seed + '/' + id
    let current = active.get(id)
    if (!current) {
      if (started++ !== id || id >= spec.games) throw Error('Unexpected new deal')
      current = { game: new Match(seed, corp, runner, undefined, undefined, false, corp.format, timing, 'headless'),
        step: 0, passes: 0, previous: {}, history: spec.run_history ? new RunHistory(spec.structured_runs) : undefined }
      active.set(id, current)
    }
    const { game, previous, step } = current
    const side = game.actingSeat, v = current.view ?? game.project(side)
    const row = policyObservation(v, side === 'corp' ? runner.cards : corp.cards, previous[side], spec, current.history)
    const ref = words(row)
    if (size !== ref.length) throw Error(JSON.stringify({ id, step, side, size, expected: ref.length,
      board: [bytes.readInt16LE(pos), ref[0]], actions: [bytes.readInt16LE(pos + 2), ref[1]], phase: v.phase }))
    const expected = Buffer.from(ref.buffer, ref.byteOffset, ref.byteLength)
    if (!expected.equals(bytes.subarray(pos, pos + size * 2))) {
      different++
      const end = 52 + ref[0] * 32
      for (let j = 0; j < size; j++) {
        const got = bytes.readInt16LE(pos + 2 * j)
        if (got === ref[j]) continue
        const index = Math.floor((j - end) / 36)
        const label = j < 52 ? 'state.' + (j - 4) : j < end ?
          'zone' + row.board[Math.floor((j - 52) / 32)][1] + '.' + (j - 52) % 32 : 'action.' + (j - end) % 36
        if (!errors.has(label)) console.error(JSON.stringify({ id, step, side, phase: v.phase, label,
          got, expected: ref[j], action: v.actions[index]?.label }))
        errors.set(label, 1 + (errors.get(label) ?? 0))
      }
    }
    const pick = replay ? replay[id][step - current.passes] : randomChoice(seed, step, v.actions)
    if (!Number.isInteger(pick) || !v.actions[pick]) throw Error('Invalid replay choice')
    previous[side] = (row.historyActions ?? row.actions)[pick]
    answers.writeUInt32LE(pick, i * 4)
    game.apply(side, v.actions[pick].key)
    current.history?.afterStep(game)
    pos += 2 * size
    current.step++
    if (spec.forced_passes) {
      const { passes, view } = forcedPasses(game, current.step, false, current.history)
      current.step += passes
      current.passes += passes
      current.view = view
      bypassed += passes
    }
    steps++
    decisions += Number(v.actions.length > 1)
    options += v.actions.length
  }
  if (pos !== bytes.length || n !== active.size) throw Error('Bad frame extent')
  if (n) worker.stdin.write(answers)
  else final = true
}
try {
  for await (const chunk of worker.stdout) {
    pending = pending.length ? Buffer.concat([pending, chunk]) : chunk
    if (pending.length < 16 || pending.length < 16 + pending.readUInt32LE(4)) continue
    frame(pending)
    pending = Buffer.alloc(0)
  }
  if (await done !== 0 || pending.length || !final || finished !== spec.games) throw Error('Incomplete native replay')
} finally {
  worker.stdin.end()
  if (!final) worker.kill()
}
console.log(JSON.stringify({ finished, steps, decisions, options, bypassed, different, errors: Object.fromEntries(errors) }))
if (different) process.exitCode = 1

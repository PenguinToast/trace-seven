// From game/
// cargo build --release --locked --offline -j2 --manifest-path rust/Cargo.toml -p trace7-live --features manual --bin trace7-engine-bench
// ./with-bun bun rust/live/engineBench.mjs [games=8] [samples=7] [loops=1] [seed=controller-v1] [random|hard] [record]
// Set samples to 0 for correctness checks only. No recorded board leaves the local pipes.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createInterface } from 'node:readline'
import { resolve } from 'node:path'
import { cpus } from 'node:os'
import { Match } from '../../engine.ts'
import { namedDesign } from '../../engine/choices.ts'
import { decks } from '../../catalog.ts'
import { randomChoice, trace } from '../../bench/rust/oracle.ts'
import { matchups } from '../../bench/neural/decks.ts'

const [count = '8', trials = '7', repeats = '1', seed = 'controller-v1', policy = 'random', mode] = process.argv.slice(2)
if (mode !== undefined && mode !== 'record') throw Error('Optional final argument is record')
const recording = mode === 'record' ? await import('./manualRecord.mjs') : undefined
const games = Number(count), samples = Number(trials), loops = Number(repeats)
if (![games, samples, loops].every(Number.isSafeInteger) || games < 1 || samples < 0 || loops < 1)
  throw Error('Expected positive games and loops, and nonnegative samples')
if (!process.versions.bun || ['ENGINE', 'ENTROPY', 'ARCHIVE'].some(k => process.env['TRACE7_NATIVE_' + k]))
  throw Error('Run with plain Bun and unset TRACE7_NATIVE_ENGINE, TRACE7_NATIVE_ENTROPY and TRACE7_NATIVE_ARCHIVE')
if (policy !== 'random' && policy !== 'hard') throw Error('Expected random or hard policy')
const choose = policy === 'hard' ? (await import('../../ai.ts')).choose : undefined
const binary = resolve(process.env.CARGO_TARGET_DIR || 'rust/target', 'release',
  process.platform === 'win32' ? 'trace7-engine-bench.exe' : 'trace7-engine-bench')
const pairs = [
  ['starter-corp', 'starter-runner'], ['boosted-corp', 'boosted-runner'],
  ['built', 'docklands'], ['built', 'conduit'], ['mirror', 'docklands'], ['mirror', 'conduit'],
]
const custom = matchups('varied')
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }

// Both controllers take an index in the current revision. Override only the
// credential on this isolated local class. Clearing Match.wire would also
// enable legacy rules. The ordinary signed implementation generates the tape.
class LocalMatch extends Match {
  wireKey(index) {
    const design = namedDesign(this.current.options[index])
    return this.wireGeneration + '.' + index + (design ? '/' + design : '')
  }
}

function open({ seed, pair: [corp, runner] }) {
  return new LocalMatch(seed, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing, 'headless')
}

function terminal(game) {
  return { revision: game.generation, turn: game.turn, winner: game.winner,
    winCondition: game.winCondition, randomIndex: game.randomIndex }
}

// Compare the manual schema. Rust omits UI-only fields and uses null where
// TypeScript omits an optional value. Array length, order and every emitted
// field must match, including all candidates and their quoted costs.
function compare(actual, expected, path) {
  if (actual === expected || actual === null && expected === undefined) return
  if (actual && expected && typeof actual === 'object' && typeof expected === 'object' &&
      Array.isArray(actual) === Array.isArray(expected) && (!Array.isArray(actual) || actual.length === expected.length)) {
    for (const key of Object.keys(actual)) compare(actual[key], expected[key], path + '.' + key)
    return
  }
  throw Error('Projection mismatch at ' + path)
}

const digest = createHash('sha256')
const cycle = pairs.length + 2
let offers = 0
function prepare(index) {
  const position = index % cycle, names = pairs[position]
  const constructed = 2 * Math.floor(index / cycle) + position - pairs.length
  const pair = names ? names.map(name => decks[name]) : custom[constructed % custom.length]
  const signed = [], memory = { corp: {}, runner: {} }
  const mode = policy === 'hard' ? 'policy' : 'random'
  const [header, ...steps] = trace(pair, { mode, waiting: true, index, seed, limit: 6000 }, view => {
    // Match bench/engineTiming.mjs. Forced moves leave seat memory untouched.
    let choice = 0
    if (!choose) choice = randomChoice(seed + '/' + index, signed.length, view.actions)
    else if (view.actions.length > 1) {
      const key = choose(view, 'hard', memory[view.side], undefined, true, 0.35)
      choice = view.actions.findIndex(a => a.key === key)
      if (choice < 0) throw Error('Hard AI returned an unavailable action at ' + index + '.' + signed.length)
    }
    signed.push(view.actions[choice])
    return choice
  })
  const end = steps.pop()
  if (end.type !== 'end' || !end.winner || end.step !== steps.length)
    throw Error('Unfinished reference game ' + index)
  const result = { revision: end.step, turn: end.state.turn, winner: end.winner,
    winCondition: end.winCondition, randomIndex: end.state.randomIndex }
  const moves = steps.map(row => [row.side, row.choice])
  const input = { seed: header.seed, ...(names ? { names } : { decks: pair }), moves, terminal: result }
  digest.update(JSON.stringify(input))
  const native = spawnSync(binary, [], { input: JSON.stringify([input]) + (recording ? '\ncheck-record\n' : '\ncheck\n'),
    encoding: 'utf8', maxBuffer: 128 * 1024 * 1024 })
  if (native.error) throw native.error
  if (native.status !== 0) throw Error('Rust preflight failed for game ' + index + ': ' + native.stderr)
  const frames = native.stdout.trimEnd().split('\n')
  assert.equal(frames.pop(), 'ok')
  if (recording) {
    const [corp, runner, facts] = JSON.parse(frames.pop())
    for (const board of [corp, runner]) {
      assert.equal(board.winner, result.winner)
      assert.equal(board.turn, result.turn)
      assert.equal(board.winCondition, result.winCondition)
    }
    recording.checkFacts([corp, runner], facts)
  }
  assert.equal(frames.length, steps.length)
  const local = open({ seed: header.seed, pair })
  const keys = []
  for (let i = 0; i < steps.length; i++) {
    const row = steps[i], actor = Number(row.side === 'runner')
    const boards = JSON.parse(frames[i])
    if (recording) recording.checkFacts(boards, boards[2])
    const here = index + '.' + i
    const current = boards[actor], waiting = boards[1 - actor]
    for (const board of [current, waiting]) assert.ok(board.corp && board.runner && board.turn === row.view.turn)
    assert.equal(current.side, row.side)
    assert.equal(current.actions.length, row.actions.length)
    assert.ok(!('actions' in waiting || 'focus' in waiting || 'accessing' in waiting))
    compare(current, { ...row.view, phase: row.phase, window: row.window, actions: row.actions }, here + '.acting')
    compare(waiting, row.waiting, here + '.waiting')
    assert.equal(current.actions[row.choice].kind, row.actions[row.choice].kind)
    compare(current.actions[row.choice], row.actions[row.choice], here + '.chosen')
    offers += current.actions.length
    // The timed TS class must resolve the very same choice as the unmodified
    // reference, including the target, label and all payment details.
    assert.equal(local.actingSeat, row.side)
    const action = local.project(row.side).actions[row.choice]
    assert.equal(action.key.split('/')[0], i + '.' + row.choice)
    assert.deepEqual({ ...action, key: signed[i].key }, signed[i], 'Local action mismatch at ' + here)
    keys.push(action.key)
    local.apply(row.side, action.key)
  }
  assert.deepEqual(terminal(local), result)
  return { pair, input, keys, kinds: signed.map(a => a.kind) }
}

const cases = Array.from({ length: games }, (_, i) => prepare(i))
const decisions = cases.reduce((n, { keys }) => n + keys.length, 0)
const report = {
  bun: process.versions.bun, cpu: cpus()[0]?.model, seed, games, policy,
  constructed: cases.filter(c => c.input.decks).length, decisions, offers,
  tapeSha256: digest.digest('hex'), samples, loops, warmups: samples ? 2 : 0,
  workload: 'Manual headless play with local revision/index commands. No networking, storage or option HMACs.',
  opening: 'New game and first menu, plus both initial views for boards. Rust also validates custom deck bytes.',
  updates: 'All moves through terminal. Boards adds two views after every nonterminal move. Rust projects the normalized subset.',
}
if (recording) {
  report.workload = 'Manual replay-only. Includes both outbound messages, audience masks, checksum, delta and compression.'
  report.opening = 'New game, initial messages and opening save.'
  report.updates = 'All moves and saves including terminal result. No recovery image, networking, database or HMACs.'
}
if (!samples) {
  console.log(JSON.stringify(report))
  process.exit(0)
}

let sink = 0
function project(g) {
  const corp = g.project('corp'), runner = g.project('runner')
  sink += corp.actions.length + runner.actions.length
}

function bunSample(lane) {
  let opening = 0, updates = 0, bytes = 0
  const boards = lane === 'boards'
  for (let n = 0; n < loops; n++) for (const { pair, input, keys, kinds } of cases) {
    const args = { pair, seed: input.seed }
    const save = recording?.recorder()
    const start = Bun.nanoseconds()
    const game = open(args)
    if (boards) project(game)
    if (save) bytes += save(game, { kind: 'opening' })
    const ready = Bun.nanoseconds()
    for (let i = 0; i < keys.length; i++) {
      game.apply(input.moves[i][0], keys[i])
      if (save) bytes += save(game, { actor: input.moves[i][0], kind: kinds[i] })
      if (boards && i + 1 < keys.length) project(game)
    }
    updates += Bun.nanoseconds() - ready
    opening += ready - start
    assert.deepEqual(terminal(game), input.terminal)
  }
  return [opening, updates, bytes]
}

const child = spawn(binary, [], { stdio: ['pipe', 'pipe', 'inherit'] })
const done = new Promise((resolve, reject) => {
  child.once('error', reject)
  child.once('close', code => code === 0 ? resolve() : reject(Error('Native worker exited ' + code)))
})
const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
child.stdin.write(JSON.stringify(cases.map(c => c.input)) + '\n')
async function rustSample(lane) {
  child.stdin.write(lane + ' ' + loops + '\n')
  const response = await lines.next()
  if (response.done) throw Error('Missing native sample')
  return JSON.parse(response.value)
}

function distribution(xs) {
  const sorted = xs.toSorted((a, b) => a - b)
  const mid = Math.floor(xs.length / 2)
  const median = xs.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2
  return { median, samples: xs }
}

function summarize(rows, field, denominator) {
  const time = runtime => distribution(rows.map(r => r[runtime][field] / loops / denominator / 1000))
  return { bunUs: time('bun'), rustUs: time('rust'),
    pairedSpeedup: distribution(rows.map(r => r.bun[field] / r.rust[field])) }
}

// Each lane gets two full unmeasured passes. Alternate which implementation
// runs first within pairs and which lane opens a round. Never run concurrently.
const results = recording ? { record: [] } : { engine: [], boards: [] }
const lanes = Object.keys(results)
try {
  for (let i = -2; i < samples; i++) {
    for (const lane of i % 2 ? lanes.toReversed() : lanes) {
      const pair = {}
      if (i % 2) pair.rust = await rustSample(lane)
      pair.bun = bunSample(lane)
      if (!(i % 2)) pair.rust = await rustSample(lane)
      if (i >= 0) results[lane].push(pair)
    }
  }
} finally {
  child.stdin.end()
  await done
}
if (!recording) assert.equal(sink, offers * loops * (samples + 2))
else {
  report.frameBytes = {}
  for (const runtime of ['bun', 'rust']) {
    const sizes = results.record.map(row => row[runtime][2] / loops)
    assert.ok(sizes[0] > 0 && sizes.every(size => size === sizes[0]))
    report.frameBytes[runtime] = sizes[0]
  }
}
for (const [lane, rows] of Object.entries(results)) report[lane] = {
  openingPerGame: summarize(rows, 0, games),
  updatePerDecision: summarize(rows, 1, decisions),
}
console.log(JSON.stringify(report, null, 2))

// From game/rust build with cargo build -p trace7-ai --example compare_policy.
// Then from game/ run node --experimental-strip-types rust/ai/comparison.mjs [seeds] [steps] [--teacher-force].
// One trajectory per acting policy. The other seat is TS in both copies,
// so an early Corp discrepancy doesn't prevent comparing Runner decisions.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { fileURLToPath } from 'node:url'
import { isDeepStrictEqual as equal } from 'node:util'
import { choose, reviewDecision } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { visitCaptions } from '../../engine/recordedMessages.ts'
import { policyRoll } from '../../policyRoll.ts'
import { privateBoard } from '../../server/model.ts'
import { projection, sides } from '../rules/projection.mjs'

const args = process.argv.slice(2)
const teacherForce = args.includes('--teacher-force')
const sizes = args.filter(arg => arg !== '--teacher-force')
if (sizes.length > 2) throw Error('Expected [seeds] [steps] [--teacher-force]')
const seeds = Number(sizes[0] ?? 8)
const steps = Number(sizes[1] ?? 160)
if (![seeds, steps].every(n => Number.isSafeInteger(n) && n > 0)) throw Error('Expected positive seed and step counts')
const levels = ['easy', 'medium', 'hard']

// Use a prebuilt executable throughout a run, even in a changing checkout.
const binary = process.env.TRACE7_AI_DRIVER ?? fileURLToPath(new URL('../target/debug/examples/compare_policy', import.meta.url))
const driver = spawn(binary, [], { stdio: ['pipe', 'pipe', 'inherit'] })
const lines = createInterface({ input: driver.stdout, crlfDelay: Infinity })[Symbol.asyncIterator]()
const closed = once(driver, 'close')
await once(driver, 'spawn')
async function ask(value, prefix = '') {
  driver.stdin.write(prefix + JSON.stringify(value) + '\n')
  const line = await lines.next()
  if (line.done) throw Error('compare_policy stopped before answering')
  return JSON.parse(line.value)
}

// Compare semantic budgets. Each engine intentionally uses its own setup
// fingerprint and its own event cursor, neither is a decision input here.
function budget(b) {
  if (!b) return null
  const { server, credits, grip, tags, hq } = b
  return { server, via: b.via ?? '', credits, clicks: b.clicks ?? null,
    grip, tags, corpCredits: b.corpCredits ?? b.corp_credits, hq }
}
function facts(ts, rust, side, level) {
  const k = rust.knowledge, r = rust.runs
  const fields = {}
  if (level === 2) {
    fields.shown = [ts.shown ?? {}, k.shown]
    fields.knownHand = [[...ts.revealed?.hand ?? []].sort(), [...k.shown_cards.hand].sort()]
    fields.knownTop = [ts.revealed?.top ?? [], k.shown_cards.top]
    if (side === 'corp') fields.hqFlood = [ts.hqFlood ?? null, k.flood]
  }
  if (side === 'runner') {
    fields.turn = [ts.turn, r.turn]
    fields.runs = [ts.runs ?? {}, r.visits]
    fields.reached = [Object.keys(ts.reached ?? {}).filter(id => ts.reached[id]).sort(), [...r.reached].sort()]
    fields.firstSeen = [ts.seen ?? {}, k.first_seen]
    fields.knownRoots = [ts.knownRoots ?? {}, k.roots]
    fields.freshRD = [ts.freshRD ?? null, r.fresh_rd]
    fields.marks = [ts.marks ?? {}, r.marks]
    fields.attempt = [budget(ts.attempt?.budget), budget(r.attempt?.budget)]
    fields.stoppedRuns = [(ts.stoppedRuns ?? []).map(budget), r.stopped.map(budget)]
  }
  return fields
}

function difference(ts, rust, path = '') {
  if (equal(ts, rust)) return
  if (ts && rust && typeof ts === 'object' && typeof rust === 'object') {
    for (const key of new Set([...Object.keys(ts), ...Object.keys(rust)])) {
      const diff = difference(ts[key], rust[key], path ? path + '.' + key : key)
      if (diff) return diff
    }
  }
  return { path, ts, rust }
}

// The policy acts on physical copies, destinations, prices and modes. Compare
// those in menu order, independent of how either client phrases a decision.
// Use the replay schema so a field such as a server label, an answer or the
// 'message' discriminant on a gameplay choice keeps its original meaning.
function decisionTrace(view) {
  const trace = projection(view)
  visitCaptions(trace, (row, text, message) => {
    delete row[text]
    delete row[message]
  }, action => {
    // The offline pilot cannot submit a private approach-pass plan.
    // Native Match attaches the control after the rules projection.
    // Its presence, authentication and recovery are checked in
    // transcript/tests/transactions/shortcuts/approaches.rs.
    delete action.passOnApproach
    delete action.costExplanation
    if (action.terms) {
      delete action.terms.effect
      delete action.terms.cost
      delete action.terms.detail
      if (!Object.keys(action.terms).length) delete action.terms
    }
  })
  return trace
}

const memory = new Map()
function inspectMemory(fields, label) {
  for (const [key, [ts, rust]] of Object.entries(fields)) {
    const stat = memory.get(key) ?? { compared: 0, differing: 0 }
    stat.compared++
    if (!equal(ts, rust)) {
      stat.differing++
      stat.first ??= { label, ...difference(ts, rust, key) }
    }
    memory.set(key, stat)
  }
}

// Preserve the reference seat before choice so diagnostics can include
// later policy overrides without replaying from an already updated memory.
function explanation(view, level, saved, opponent, roll, key, index) {
  const r = reviewDecision(view, level, saved, opponent, true, roll)
  if (r.selected.action.key !== key) throw Error('Review did not reproduce the reference choice')
  const scores = new Map(r.menu.map(p => [p.action.key, { score: p.score, reason: p.reason }]))
  return {
    selected: { score: r.selected.score, reason: r.selected.reason },
    menu: { ts: scores.get(key) ?? null, rust: scores.get(view.actions[index]?.key) ?? null },
    stages: r.decisions.map(d => d.rule),
  }
}

const phases = new Map()
function phaseStats(seat, phase) {
  const key = seat + '/' + phase
  if (!phases.has(key)) phases.set(key, { seat, phase, compared: 0, differing: 0, first: 0 })
  return phases.get(key)
}

async function compare(format, level, seat, seed, row) {
  const pair = sides.map(side => decks[format + '-' + side])
  const ts = new Match(seed, ...pair)
  const saved = { corp: {}, runner: {} }
  let diverged = false
  const opening = await ask({ seed, level, seat, decks: pair, teacher_force: teacherForce }, 'start ')
  if (!opening.ready) return { error: opening.error ?? 'No opening' }
  if (teacherForce && !opening.teacherForce) throw Error('Rebuild compare_policy for teacher forcing')
  for (let i = 0; i < steps; i++) {
    const side = ts.actingSeat
    // Use the live bot's seat boundary before choosing and comparing. It
    // orders disclosed HQ cards and links temporary access handles across
    // the hand, focus and action targets within this decision only.
    const view = privateBoard(ts.project(side, false), side)
    const own = pair[sides.indexOf(side)].cards
    const opponent = level === 2 ? pair[1 - sides.indexOf(side)].cards : undefined
    const ordinal = ts.decisionNumber
    const roll = policyRoll(seed, view, ordinal)
    const board = { ...view, decklist: own }
    const prior = side === seat ? structuredClone(saved[side]) : undefined
    const key = choose(board, level, saved[side], opponent, true, roll)
    const index = view.actions.findIndex(a => a.key === key)
    if (index < 0) throw Error('TS chose a missing action')
    const rust = await ask({ index, roll })
    const label = [format, levels[level], seat, seed, i, side, view.phase].join('/')
    if (rust.error) return { label, error: rust.error }
    if (!rust.view) return { label, engine: { winner: rust.winner } }
    const menu = decisionTrace(view), actual = decisionTrace(rust.view)
    const diff = difference(ordinal, rust.ordinal, 'decisionNumber') ?? difference(menu, actual)
    if (diff) return { label, engine: diff }
    if (side === seat) {
      const stats = phaseStats(seat, view.phase)
      stats.compared++
      row.compared++
      if (index !== rust.index) {
        if (!Number.isSafeInteger(rust.index) || !actual.actions[rust.index]) return { label, error: 'Invalid policy index' }
        stats.differing++
        row.choice++
        if (!diverged) stats.first++
        const result = {
          label, roll, first: !diverged,
          choice: { ts: menu.actions[index], rust: actual.actions[rust.index] },
          reference: explanation(board, level, prior, opponent, roll, key, rust.index),
        }
        if (!teacherForce) return result
        console.log(JSON.stringify({ format, level, seat, seed, ...result }))
        diverged = true
      } else row.same++
      inspectMemory(facts(saved[side], rust.memory, seat, level), label)
    }
    ts.apply(side, key)
    if ((ts.winner ?? null) !== rust.winner) {
      return { label, engine: difference(ts.winner ?? null, rust.winner, 'winner') }
    }
    if (ts.winner) return { completed: true }
  }
  return { capped: true }
}

const rows = []
let failed = false
try {
  for (const format of ['starter', 'boosted']) for (const level of [0, 1, 2]) for (const seat of sides) {
    const row = { format, difficulty: levels[level], seat, compared: 0, same: 0,
      choice: 0, engine: 0, error: 0, completed: 0, capped: 0 }
    for (let n = 0; n < seeds; n++) {
      const seed = 'compare-' + n
      const result = await compare(format, level, seat, seed, row)
      if (result.choice || result.engine || result.error) {
        console.log(JSON.stringify({ format, level, seat, seed, ...result }))
      }
      if (result.choice) continue
      const outcome = result.engine ? 'engine' :
        result.error ? 'error' : result.completed ? 'completed' : 'capped'
      row[outcome]++
      if (result.error) failed = true
    }
    rows.push(row)
  }
} finally {
  driver.stdin.end()
  const [code] = await closed
  if (code !== 0) throw Error('compare_policy exited ' + code)
}

console.table(rows)
console.log(teacherForce
  ? 'Each engine follows the reference action on every matching menu. Private memory follows that action. Projection and engine differences still end the game.'
  : 'First disagreement ends each shared trajectory. Same choices count only when seat projection and menu also match.')
console.log('Choice counts are decisions. First counts the first policy disagreement in each game.')
console.table([...phases.values()].sort((a, b) => b.differing - a.differing))
console.log('Next-memory comparisons cover the observed fields below only. Intent, fingerprints and other private policy state are excluded.')
console.table([...memory].map(([name, { compared, differing }]) => ({ name, compared, differing })))
for (const stat of memory.values()) if (stat.first) console.log(JSON.stringify({ firstMemoryDifference: stat.first }))
if (failed) process.exitCode = 1

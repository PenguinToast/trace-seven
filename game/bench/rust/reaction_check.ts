/** Run a single manual-order case or verify a whole family against the same native binary. */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { isDeepStrictEqual, parseArgs } from 'node:util'
import { randomChoice, trace, withListeners } from './oracle.ts'
import type { PreventionCounts } from './listener_trace.ts'

type Row = ReturnType<typeof trace> extends Generator<infer T> ? T : never
type Options = { verify?: string; index?: number; quiet?: boolean; listeners?: boolean; onMatch?: (rows: Row[]) => void }

type Alternative = {
  event: string; pair: string; first: string; seed: string; step: number; replay: () => Row[]
}

// Keep the registered lists and earlier choices, never a clone of referee
// state. Replay the deal with TS and check the original prefix byte for byte
// through the decision menu. The new choice is the only allowed difference.
function alternative(rows: Row[], at: number, pick: number, event: string, pair: string, first: string): Alternative {
  const game = rows[0], menu = rows[at + 1]
  if (game.type !== 'game' || menu.type !== 'step' || menu.step !== at ||
      !game.seed.endsWith('/' + game.index)) throw Error('Expected a complete reaction prefix')
  const { seed, index, corp, runner } = game
  const choices = rows.slice(1, at + 1).map(r => {
    if (r.type !== 'step') throw Error('Missing prefix decision')
    return r.choice
  })
  const digest = (path: Row[]) => createHash('sha256').update(JSON.stringify(path.slice(0, at + 2))).digest('hex')
  const expected = digest([...rows.slice(0, at + 1), { ...menu, choice: pick }])
  return {
    event, pair, first, seed, step: at,
    replay() {
      let cursor = 0
      const spec = { index, seed: seed.slice(0, seed.lastIndexOf('/')), mode: 'policy' as const,
        limit: at + 1 + 24, tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
      const branch = Array.from(trace([corp, runner], spec, v => {
        const step = cursor++
        return step < at ? choices[step] : step === at ? pick : randomChoice(seed, step, v.actions)
      }))
      if (digest(branch) !== expected) throw Error('Changed reaction prefix at ' + seed + ' step ' + at)
      return branch
    },
  }
}

// Count only sources offered together to the same player in a verified
// order menu. A third source being chosen gives no evidence about which
// member of this pair resolves first. Identical prints remain one pair.
export function orderCoverage(branches = false) {
  const events = new Map<string, Map<string, Set<string>>>()
  const candidates = new Map<string, Alternative>()
  return {
    onMatch(rows: Row[]) {
      for (const r of rows) {
        if (r.type !== 'step' || r.actions[0]?.pickPurpose !== 'order') continue
        for (const [i, a] of r.actions.entries()) {
          if (!a.id || !a.trigger) continue
          for (let j = i + 1; j < r.actions.length; j++) {
            const b = r.actions[j]
            if (!b.id || b.trigger !== a.trigger) continue
            const key = [a.id, b.id].sort().join('+')
            let pairs = events.get(a.trigger)
            if (!pairs) events.set(a.trigger, pairs = new Map())
            let first = pairs.get(key)
            if (!first) pairs.set(key, first = new Set())
            if (r.choice === i) first.add(a.id)
            if (r.choice === j) first.add(b.id)
            if (branches && a.id !== b.id) {
              for (const [id, pick] of [[a.id, i], [b.id, j]] as const) {
                const which = [a.trigger, key, id].join('/')
                if (first.has(id)) candidates.delete(which)
                else if (!candidates.has(which))
                  candidates.set(which, alternative(rows, r.step, pick, a.trigger, key, id))
              }
            }
          }
        }
      }
    },
    pairs: (event: string) => [...(events.get(event)?.keys() ?? [])].sort(),
    alternatives: () => [...candidates.values()],
    summary: () => Object.fromEntries([...events.keys()].sort().map(event => {
      const pairs = events.get(event)!
      const both: string[] = [], missing: string[] = [], duplicates: string[] = []
      for (const pair of [...pairs.keys()].sort()) {
        const [a, b] = pair.split('+')
        if (a === b) duplicates.push(pair)
        else if (pairs.get(pair)!.size === 2) both.push(pair)
        else missing.push(pair)
      }
      return [event, { pairs: pairs.size, both, missing, duplicates }]
    })),
  }
}

// Include the terminal row even for a truncated prefix. A choice can
// generate and resolve a whole new window after the last recorded menu.
export function listenerCounts(rows: Row[]) {
  const header = rows[0]
  if (header?.type !== 'game' || header.version !== 2 || header.listeners !== true)
    throw Error('Expected listener trace version 2')
  const matched: Record<string, number> = {}, fired: Record<string, number> = {}
  const prevention: PreventionCounts = { windows: 0, eligible: {}, invoked: {} }
  let windows = 0
  for (const row of rows.slice(1)) {
    if (row.type === 'game' || !Array.isArray(row.listeners)) throw Error('Missing listener records')
    for (const name of row.listeners) {
      if (name === 'match') windows++
      else if (name === 'prevention') prevention.windows++
      else if (name.startsWith('beforeDamage:') || name.startsWith('interrupt:beforeDamage:')) {
        const invoked = name.startsWith('interrupt:')
        const counter = invoked ? prevention.invoked : prevention.eligible
        const key = invoked ? name.slice('interrupt:'.length) : name
        if (!prevention.windows) throw Error('Missing prevention snapshot')
        counter[key] = (counter[key] ?? 0) + 1
      } else if (name.startsWith('fire:') && name.includes(':', 5)) {
        const key = name.slice(5)
        fired[key] = (fired[key] ?? 0) + 1
      } else matched[name] = (matched[name] ?? 0) + 1
    }
  }
  return { games: 1, rows: rows.length - 1, checked: rows.length - 1, windows, matched, fired,
    ...(prevention.windows && { prevention }) }
}

export function reactionCases<P extends object>(cases: readonly P[], probe: (plan: P) => Row[], canFinish = false) {
  return ({ verify, index: only, quiet, listeners, onMatch }: Options) => {
    if (!cases.length || (only !== undefined && !cases[only])) throw Error('Unknown or empty reaction case')
    let matched = 0, total = 0, decisions = 0
    for (const [index, plan] of cases.entries()) {
      if (only !== undefined && index !== only) continue
      const rows = listeners ? withListeners(() => probe(plan)) : probe(plan)
      const steps = rows.length - 2, end = rows.at(-1)
      if (steps < 1 || rows[0]?.type !== 'game' || !rows[0].tensors ||
          end?.type !== 'end' || end.step !== steps || (!canFinish && !end.truncated)) {
        throw Error('Invalid reference trace for case ' + index)
      }
      const counts = listeners ? listenerCounts(rows) : undefined
      const input = rows.map(row => JSON.stringify(row) + '\n').join('')
      if (!verify) { process.stdout.write(input); continue }
      const result = spawnSync(verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
      if (result.error) throw result.error
      if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
      // A matching prefix exits 1 too. Require a complete tensor and menu comparison.
      const r = JSON.parse(result.stdout), terminal = !end.truncated
      const ok = result.status === (terminal ? 0 : 1) && r.passed === terminal && r.games === 1 &&
        r.truncated === Number(!terminal) && r.complete === Number(terminal) &&
        r.prefixSteps === steps && r.checkedMenus === steps && r.checkedTensors === steps &&
        r.differentTensors === 0 && r.mismatched === 0 && r.unsupported === 0 &&
        (!listeners || isDeepStrictEqual(counts, r.listeners))
      if (!quiet || !ok) console.log(JSON.stringify({ index, ...plan, steps, ...(canFinish && { terminal }),
        matched: ok, prefix: r.prefixSteps, first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
      if (!ok) process.exitCode = 1
      else onMatch?.(rows)
      matched += Number(ok)
      total++
      decisions += steps
    }
    return { matched, total, decisions }
  }
}

export function runCases(check: (options: Options) => void) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' }, listeners: { type: 'boolean' } } })
  check({ verify: values.verify, listeners: values.listeners, index: values.case === undefined ? undefined : Number(values.case) })
}

/** Run a single manual-order case or verify a whole family against the same native binary. */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { isDeepStrictEqual, parseArgs } from 'node:util'
import { randomChoice, trace, withListeners } from './oracle.ts'
import type { PreventionCounts } from './listener_trace.ts'
import { ACCESS_PROFILE, CORP_PROFILE, CURRENT_PROFILE } from './tensor.ts'

type Row = ReturnType<typeof trace> extends Generator<infer T> ? T : never
type Options = {
  verify?: string; index?: number; quiet?: boolean; listeners?: boolean; currentLinks?: boolean
  onTrace?: (rows: Row[]) => void
  onMatch?: (rows: Row[]) => void
}

type Alternative = {
  event: string; pair: string; first: string; seed: string; step: number; replay: () => Row[]
}

function replaySpec(game: Extract<Row, { type: 'game' }>, limit: number, profile = game.tensorProfile) {
  const { seed, index, mode, listeners } = game
  if (!seed.endsWith('/' + index) || !game.tensors ||
      (profile !== CORP_PROFILE && profile !== ACCESS_PROFILE && profile !== CURRENT_PROFILE))
    throw Error('Invalid reaction replay header')
  return { index, seed: seed.slice(0, seed.lastIndexOf('/')), mode, limit, listeners,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true,
    corpText: profile === CORP_PROFILE, accessLinks: profile !== CORP_PROFILE, currentLinks: profile === CURRENT_PROFILE }
}

// Regenerate each seat's history from the opening. The referee rows are
// comparison evidence only. The encoder sees the usual acting projection.
export function replayCurrent(rows: Row[]) {
  const game = rows[0]
  if (game?.type !== 'game') throw Error('Missing reaction replay header')
  const spec = replaySpec(game, rows.length - 2, CURRENT_PROFILE)
  let cursor = 0
  const replay = Array.from(trace([game.corp, game.runner], spec, () => {
    const row = rows[++cursor]
    if (row?.type !== 'step') throw Error('Missing reaction decision')
    return row.choice
  }))
  if (replay.length !== rows.length) throw Error('Changed reaction length for ' + game.seed)
  for (const [i, row] of replay.entries()) {
    const before = rows[i]
    const expected = before.type === 'game' ? { ...before, tensorProfile: CURRENT_PROFILE }
      : before.type === 'step' && row.type === 'step' && game.tensorProfile !== CURRENT_PROFILE
        ? { ...before, tensor: row.tensor } : before
    if (!isDeepStrictEqual(expected, row)) throw Error('Changed reaction trace at ' + game.seed + ' row ' + i)
  }
  return replay
}

// Keep the registered lists and earlier choices, never a clone of referee
// state. Replay the deal with TS and check the original prefix byte for byte
// through the decision menu. The new choice is the only allowed difference.
function alternative(rows: Row[], at: number, pick: number, event: string, pair: string, first: string): Alternative {
  const game = rows[0], menu = rows[at + 1]
  if (game.type !== 'game' || menu.type !== 'step' || menu.step !== at) throw Error('Expected a complete reaction prefix')
  const { seed, corp, runner } = game
  const spec = replaySpec(game, at + 1 + 24)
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

type Menu = Extract<Row, { type: 'step' }>['actions']

// The referee can order different triggers together or offer multiple
// copies of one print. Distinguish a repeated source with different
// subjects from two sources. Some actions carry no public address at all.
function orderKind(menu: Menu) {
  if (menu[0]?.pickPurpose !== 'order') return
  if (new Set(menu.map(a => a.trigger)).size > 1) return 'mixed'
  const repeats = menu.filter(a => a.id && menu.some(b => b !== a && b.id === a.id))
  if (!repeats.length) return
  if (repeats.some(a => !a.card)) return 'ambiguous'
  if (new Set(repeats.map(a => a.card)).size === repeats.length) return 'copies'
  if (repeats.every(a => a.triggerSubject) &&
      new Set(repeats.map(a => a.card + '/' + a.triggerSubject)).size === repeats.length) return 'subjects'
  return 'ambiguous'
}

// Count exact menus, not pairs of names. A different earlier choice is
// a different occurrence even if both printed cards remain in place.
// Expand only the verified baseline, never a tree of random suffixes.
export function physicalOrders() {
  const menus = new Map<string, {
    kind: NonNullable<ReturnType<typeof orderKind>>
    selected: Set<number>
    options: Alternative[]
  }>()
  function record(rows: Row[], discover: boolean) {
    const game = rows[0]
    if (game?.type !== 'game') throw Error('Expected a reaction trace')
    const choices: number[] = []
    for (const r of rows) {
      if (r.type !== 'step') continue
      const kind = orderKind(r.actions)
      if (kind) {
        const key = JSON.stringify([game, choices, r.actions])
        if (!menus.has(key) && discover) {
          const labels = r.actions.map(a => [a.trigger, a.id, a.card, a.triggerSubject].join(':'))
          const options = labels.map((label, i) =>
            alternative(rows, r.step, i, kind, labels.join('+'), i + '/' + label))
          menus.set(key, { kind, selected: new Set(), options })
        }
        menus.get(key)?.selected.add(r.choice)
      }
      choices.push(r.choice)
    }
  }
  return {
    baseline: (rows: Row[]) => record(rows, true),
    checked: (rows: Row[]) => record(rows, false),
    alternatives: () => [...menus.values()].flatMap(m => m.options.filter((_, i) => !m.selected.has(i))),
    summary() {
      const counts: Record<string, { menus: number; options: number; selected: number }> = {}
      for (const { kind, options, selected } of menus.values()) {
        const group = counts[kind] ??= { menus: 0, options: 0, selected: 0 }
        group.menus++
        group.options += options.length
        group.selected += selected.size
      }
      return counts
    },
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
  return ({ verify, index: only, quiet, listeners, currentLinks, onTrace, onMatch }: Options) => {
    if (!cases.length || (only !== undefined && !cases[only])) throw Error('Unknown or empty reaction case')
    let matched = 0, total = 0, decisions = 0
    for (const [index, plan] of cases.entries()) {
      if (only !== undefined && index !== only) continue
      const original = listeners ? withListeners(() => probe(plan)) : probe(plan)
      const rows = currentLinks ? replayCurrent(original) : original
      const steps = rows.length - 2, end = rows.at(-1)
      if (steps < 1 || rows[0]?.type !== 'game' || !rows[0].tensors ||
          end?.type !== 'end' || end.step !== steps || (!canFinish && !end.truncated)) {
        throw Error('Invalid reference trace for case ' + index)
      }
      const counts = listeners ? listenerCounts(rows) : undefined
      const input = rows.map(row => JSON.stringify(row) + '\n').join('')
      if (!verify) { process.stdout.write(input); continue }
      onTrace?.(rows)
      total++
      decisions += steps
      const result = spawnSync(verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
      if (result.error) throw result.error
      // An unresolved address aborts the Rust encoder before it can return
      // a JSON report. Fail this case, but let the sweep find other gaps.
      if (currentLinks && !result.stdout && result.status === 1) {
        const line = result.stderr.match(/Oracle line (\d+): /)
        const row = line && rows[Number(line[1]) - 1]
        const focus = row?.type === 'step' && row.view.focus
        console.log(JSON.stringify({ index, ...plan, steps, seed: rows[0].seed, matched: false, first: result.stderr.trim(),
          ...(row?.type === 'step' && { step: row.step, side: row.side, phase: row.phase }),
          ...(focus && 'id' in focus && { focus: focus.id }) }))
        process.exitCode = 1
        continue
      }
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
    }
    return { matched, total, decisions }
  }
}

export function runCases(check: (options: Options) => void) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' },
    listeners: { type: 'boolean' }, 'current-links': { type: 'boolean' } } })
  check({ verify: values.verify, listeners: values.listeners, currentLinks: values['current-links'],
    index: values.case === undefined ? undefined : Number(values.case) })
}

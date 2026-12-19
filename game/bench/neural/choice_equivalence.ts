/**
 * Offline acting-seat menu audit. Supply a compact 9 pass development rotation
 * with sibling .choices.json and .audit.json. Example from game/:
 * bun bench/neural/choice_equivalence.ts WORKLOAD.json --games 54 --stride 17 --start 0 --perturb 4
 * E360's second disjoint sample uses --games 108 --start 54, also at stride 17.
 * Full v2 sees the same decision schedule. No logits, weights or hidden labels.
 * Compare inputSha256 on the same tape across engine revisions. Tie counts
 * alone would miss a change in an observation that still distinguishes actions.
 * --reorder also checks a second, independently remembered menu order. Keep
 * printed alternatives in place when their ordinal carries meaning.
 * --strip-history combines that permutation with renamed choices and no
 * projected history. Only full v2 gets the acting seat's transcript back.
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { isDeepStrictEqual as equal, parseArgs } from 'node:util'
import { type Memory, observeDecision, rememberAction } from '../../ai/memory.ts'
import { Match } from '../../engine.ts'
import type { Action, Face, Player, Side, View } from '../../types.ts'
import { auditor, type Workload } from '../rust/audit.ts'
import { forcedPasses, policyObservation, RunHistory } from '../rust/tensor.ts'
import { encode } from './encode2.ts'
import { seatEvidence } from './worlds.ts'

type Profile = 'compact9' | 'full2'
type Menu = Pick<ReturnType<typeof encode>, 'board' | 'actions'>

function groups(keys: (string | undefined)[]) {
  const byKey = new Map<string, number[]>()
  keys.forEach((key, i) => {
    if (key === undefined) return
    const group = byKey.get(key)
    if (group) group.push(i)
    else byKey.set(key, [i])
  })
  return [...byKey.values()].filter(group => group.length > 1)
}

/** Sufficient structural ties for the ordinary linked policy in model.py.
 * project() omits outgoing addresses. _members() adds one hop of incoming
 * messages. Preserve channel and addition order, even when sums might agree.
 * This deliberately makes no claim for optional relation/server variants. */
export function ties(profile: Profile, moves: Action[], { board, actions }: Menu) {
  const cache = new Map<number, string>([[0, 'null']])
  const atom = (row: number[]) => row.slice(0, 20).concat(row.slice(22)).join(',')
  function lookup(slot: number) {
    const known = cache.get(slot)
    if (known) return known
    const parts = [atom(board[slot - 1])]
    for (const col of [20, 21]) for (const row of board)
      if (row[col] === slot) parts.push(col + '=' + atom(row))
    const key = parts.join('|')
    cache.set(slot, key)
    return key
  }
  const exact = groups(actions.map(row => row.join(',')))
  const ordinal = profile === 'full2' ? 23 : 21
  const ordered = groups(actions.map((row, i) => {
    if (moves[i].kind !== 'choice' || row[ordinal] <= (ordinal === 23 ? 32 : 0)) return
    const copy = row.slice()
    copy[ordinal] = 0
    return copy.join(',')
  })).filter(group => new Set(group.map(i => actions[i][ordinal])).size > 1)
  // Resolve addresses only when the remaining features already agree.
  const candidates = groups(actions.map(row => row.slice(0, 2).concat(row.slice(4)).join(',')))
  const effective = candidates.flatMap(indices => groups(indices.map(i =>
    lookup(actions[i][2]) + '#' + lookup(actions[i][3]))).map(group => group.map(i => indices[i])))
  return { exact, effective, ordered }
}

// Different group boundaries can hide the same ambiguous pair. Count
// only pairs tied on the left and distinguishable on the right. Both
// inputs partition the same menu and omit unique choices.
export function exclusivePairs(left: number[][], right: number[][]) {
  const other = new Map<number, number>()
  right.forEach((group, i) => group.forEach(move => other.set(move, i)))
  let pairs = 0
  for (const group of left) {
    const seen = new Map<number, number>()
    group.forEach((move, i) => {
      pairs += i
      const id = other.get(move)
      if (id === undefined) return
      const same = seen.get(id) ?? 0
      pairs -= same
      seen.set(id, same + 1)
    })
  }
  return pairs
}

// Classify after comparing tensors. A copy difference is not a claim that
// two moves are interchangeable. Never export handles, wire keys or labels.
const fields: (keyof Action)[] = [
  'kind', 'id', 'server', 'fixedServer', 'mode', 'abilityMode', 'dynamic', 'access', 'accessSource',
  'answer', 'pickPurpose', 'trigger', 'abilityIndex', 'subIndex', 'creditCost', 'clickCost', 'installCost',
  'trashFromHQ', 'pickGain', 'triggerIncome', 'deckPosition', 'breakCount', 'boostCredits', 'discardCount',
  'earlyAnswer', 'secondary', 'defaultDecline', 'runTargets', 'passOnApproach', 'keepTurnPass', 'subEffect',
]
export function category(moves: Action[]) {
  const differs = (key: keyof Action) => moves.some(a => !equal(a[key], moves[0][key]))
  if (fields.some(differs)) return 'structured'
  if (differs('card') || differs('target') || differs('triggerSubject') || differs('accessUid')) return 'copies'
  return differs('label') ? 'wording' : 'repeated'
}

function counts() {
  return { menus: 0, groups: 0, selected: 0, structured: 0, copies: 0, wording: 0, repeated: 0 }
}
function profile() {
  return { exact: counts(), effective: counts(), ordered: counts(), changedByCaption: 0, changedRows: 0 }
}
function count(stats: ReturnType<typeof profile>, view: View, rows: Menu, name: Profile, chosen: number) {
  const result = ties(name, view.actions, rows)
  for (const kind of ['exact', 'effective', 'ordered'] as const) {
    const tally = stats[kind], groups = result[kind]
    tally.menus += +(groups.length > 0)
    tally.selected += +groups.some(g => g.includes(chosen))
    tally.groups += groups.length
    for (const group of groups) tally[category(group.map(i => view.actions[i]))]++
  }
  return result.effective
}

export function perturb(v: View): View {
  // Preserve the printed and granted effects even when the card renderer
  // replaces every localized subroutine label, including on a hosted copy.
  function face(f: Face): Face {
    if (!f.subs && !f.hosted) return f
    return { ...f, hosted: f.hosted?.map(face),
      subs: f.subs?.map(s => ({ ...s, label: 'changed subroutine', labelMessage: undefined })) }
  }
  const player = (p: Player): Player => ({ ...p, identity: face(p.identity), hand: p.hand.map(face),
    discard: p.discard.map(face), scored: p.scored.map(face), other: p.other.map(face) })
  return { ...v, prompt: 'changed', promptMessage: undefined, log: [], logMessages: undefined, logCount: undefined,
    unavailable: undefined, nextUnavailable: undefined, prohibitedRuns: undefined,
    corp: player(v.corp), runner: player(v.runner), rig: v.rig.map(face), focus: v.focus && face(v.focus),
    // Keep the seat-local ordinal stream, actions and typed causes intact.
    // Collapse all caption positions as if the renderer produced no lines.
    events: v.events?.map(e => ({ ...e, at: 0, offset: undefined })),
    choices: v.choices?.map(c => ({ ...c, effect: '', effectMessage: undefined,
      value: undefined, valueMessage: undefined })),
    servers: v.servers.map((s, i) => ({ ...s, label: 'changed server ' + i, ice: s.ice.map(face), root: s.root.map(face) })),
    effectChoices: v.effectChoices && { ...v.effectChoices,
      rows: v.effectChoices.rows.map((r, i) => ({ ...r, label: 'changed effect ' + i,
        labelMessage: undefined, warning: undefined, warningMessage: undefined })) },
    actions: v.actions.map((a, i) => ({ ...a, label: 'changed ' + i, labelMessage: undefined, message: undefined,
      pickVerb: 'changed verb', pickVerbMessage: undefined, costExplanation: undefined,
      terms: undefined, triggerText: undefined, triggerMessage: undefined, abilityOrder: undefined })) }
}

function projections(spec: Workload, transcript?: Match) {
  const history = new RunHistory()
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const previous: Partial<Record<Side, number[]>> = {}, previousFull: typeof previous = {}
  return (v: View, list: Record<string, number>, selected: number) => {
    const side = v.side
    const compact9 = policyObservation(v, list, previous[side], spec, history)
    const evidence = transcript ? seatEvidence(transcript, v) : v
    const x = observeDecision(evidence, 'hard', memory[side], list)
    const full2 = encode(evidence, list, memory[side], previousFull[side])
    previous[side] = (compact9.historyActions ?? compact9.actions)[selected]
    previousFull[side] = full2.actions[selected]
    rememberAction(x, v.actions[selected], memory[side])
    return { compact9, full2 }
  }
}

/** Reverse the remaining slots. This permutation is its own inverse, so the
 * same map restores both action rows and the chosen index. Inspect compact
 * history too, before addresses are resolved for the current board. */
export function menuOrder(moves: Action[], compact: number[][], full: number[][]) {
  if (moves.length !== compact.length || moves.length !== full.length) throw Error('Incomplete menu')
  const slots = moves.map((a, i) => a.kind === 'choice' && (compact[i][21] > 0 || full[i][23] > 32) ? -1 : i)
  const free = slots.filter(i => i >= 0)
  return slots.map((slot, i) => slot < 0 ? i : free.pop()!)
}

type Project = ReturnType<typeof projections>
function orderCheck(v: View, choice: number, list: Record<string, number>, actual: ReturnType<Project>, project: Project) {
  const order = menuOrder(v.actions, actual.compact9.historyActions ?? actual.compact9.actions, actual.full2.actions)
  const shuffled = project({ ...v, actions: order.map(i => v.actions[i]) }, list, order[choice])
  const restore = (rows: number[][]) => order.map(i => rows[i])
  const differences = []
  for (const name of ['compact9', 'full2'] as const) {
    const before = actual[name], after = shuffled[name]
    if (!equal(before.state, after.state)) differences.push(name + '.state')
    if (!equal(before.board, after.board)) differences.push(name + '.board')
    if (!equal(before.actions, restore(after.actions))) differences.push(name + '.actions')
  }
  const history = shuffled.compact9.historyActions
  if (!equal(actual.compact9.historyActions, history && restore(history)))
    differences.push('compact9.historyActions')
  return { moved: order.filter((j, i) => j !== i).length, selected: order[choice] !== choice, differences }
}

function main() {
  const { positionals, values } = parseArgs({ allowPositionals: true, options: {
    games: { type: 'string', default: '1' }, start: { type: 'string', default: '0' },
    stride: { type: 'string', default: '1' }, perturb: { type: 'string', default: '4' },
    reorder: { type: 'boolean' }, 'strip-history': { type: 'boolean' },
  } })
  const strip = values['strip-history']
  if (strip && !values.reorder) throw Error('--strip-history requires --reorder')
  const [path] = positionals
  if (positionals.length !== 1 || !path.endsWith('.json')) throw Error('Expected WORKLOAD.json')
  const read = (suffix: string) => JSON.parse(readFileSync(path.slice(0, -5) + suffix + '.json', 'utf8'))
  const spec: Workload = read('')
  const verify = auditor(spec, 'reference')
  if (!spec.current_links || !spec.forced_passes || spec.structured_runs || spec.linked_choices)
    throw Error('Expected compact 9 pass')
  const games = Number(values.games), start = Number(values.start), stride = Number(values.stride)
  const noisy = Number(values.perturb)
  if (![games, start, stride, noisy].every(Number.isSafeInteger) || start < 0 || start >= spec.games ||
      games < 1 || games > spec.games || stride < 1 || stride > spec.games || noisy < 0)
    throw Error('Invalid sample bounds')
  const choices: number[][] = read('.choices'), checks = read('.audit').checked
  const sample = new Set<number>()
  const order = { menus: 0, choices: 0, selected: 0, differences: {} as Record<string, number> }
  const hashes = { full2: createHash('sha256'), compact9: createHash('sha256') }
  const stats = { games, start, stride, rows: 0, steps: 0, menus: 0, options: 0, perturbed: 0, perturbedRows: 0, reminderRows: 0,
    compact9: profile(), full2: profile(), compact9OnlyGroups: 0, full2OnlyGroups: 0,
    compact9OnlyPairs: 0, full2OnlyPairs: 0 }
  let deal = start
  for (let n = 0; n < games; n++, deal = (deal + stride) % spec.games) {
    if (sample.has(deal)) throw Error('Repeated sample deal')
    sample.add(deal)
    const transcript = choices[deal]
    const receipt = verify({ deal, choices: transcript, complete: true })
    if (!equal(receipt, checks[deal])) throw Error('Audit mismatch at deal ' + deal)
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined,
      { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
    const current = projections(spec), altered = n < noisy ? projections(spec) : undefined
    const reordered = values.reorder ? projections(spec, strip ? game : undefined) : undefined
    let steps = 0
    for (const choice of transcript) {
      const side = game.actingSeat, v = game.project(side)
      const list = side === 'corp' ? runner.cards : corp.cards
      const actual = current(v, list, choice), alternate = altered?.(perturb(v), list, choice)
      if (reordered) {
        const visible = strip ? { ...perturb(v), events: undefined, eventCount: undefined } : v
        const check = orderCheck(visible, choice, list, actual, reordered)
        order.menus += +(check.moved > 0)
        order.choices += check.moved
        order.selected += +check.selected
        for (const k of check.differences) order.differences[k] = (order.differences[k] ?? 0) + 1
      }
      for (const name of ['compact9', 'full2'] as const) {
        const { state, board, actions } = actual[name]
        hashes[name].update(JSON.stringify([deal, steps, side, choice, state, board, actions]) + '\n')
      }
      if (alternate) {
        // Even a sole encoded action can affect the next observation.
        stats.perturbedRows++
        if (v.choices?.length) stats.reminderRows++
        const voluntary = v.actions.length > 1
        stats.perturbed += +voluntary
        for (const name of ['compact9', 'full2'] as const) {
          if (equal(actual[name], alternate[name])) continue
          stats[name].changedRows++
          stats[name].changedByCaption += +voluntary
        }
      }
      if (v.actions.length > 1) {
        stats.menus++
        stats.options += v.actions.length
        const nine = count(stats.compact9, v, actual.compact9, 'compact9', choice)
        const full = count(stats.full2, v, actual.full2, 'full2', choice)
        stats.compact9OnlyPairs += exclusivePairs(nine, full)
        stats.full2OnlyPairs += exclusivePairs(full, nine)
        stats.compact9OnlyGroups += nine.filter(g => !full.some(h => equal(g, h))).length
        stats.full2OnlyGroups += full.filter(g => !nine.some(h => equal(g, h))).length
      }
      game.apply(side, v.actions[choice].key)
      steps += 1 + forcedPasses(game, steps + 1, true).passes
    }
    if (steps !== receipt.steps || game.winner !== receipt.winner) throw Error('Replay drift at deal ' + deal)
    stats.rows += transcript.length
    stats.steps += steps
  }
  const inputSha256 = { full2: hashes.full2.digest('hex'), compact9: hashes.compact9.digest('hex') }
  console.log(JSON.stringify({ ...stats, inputSha256, ...(values.reorder && { order }), ...(strip && { stripped: true }) }, null, 2))
  if (values.reorder && (!order.selected || Object.keys(order.differences).length)) throw Error('Menu order check failed')
  if (stats.compact9.changedRows || stats.full2.changedRows) throw Error('Presentation changed a training observation')
}

if (import.meta.main) main()

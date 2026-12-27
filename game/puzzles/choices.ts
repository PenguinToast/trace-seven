import { isDeepStrictEqual } from 'node:util'
import { createHash } from 'node:crypto'
import { decisionLabel } from '../decisionLabels.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { labeled } from '../engine/messages.ts'
import { pauseSettings } from '../engine/timing.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { orderedFundingPlan } from '../engine/fundingPlan.ts'
import { positionCopies } from './locations.ts'
import { InvalidInstall, InvalidDiscard, InvalidPick } from '../engine/errors.ts'
import { bundlePlan } from './bundle.ts'
import type { PuzzleMove } from './types.ts'
import { stableJSON } from '../stableJSON.ts'
import { puzzlePause, withoutUIDs } from './recording.ts'
import type { Action, Face, MovePlan, View } from '../types.ts'

// Match UIDs change with the puzzle seed. When the print alone can't
// distinguish two legal plays, use the copy's location in the solver's view.
function locations(v: View) {
  const at = new Map<string, string>()
  for (const [location, face] of positionCopies<Face>(v, f => f.hosted)) at.set(face.uid, location)
  return at
}

type Mode = (key: string) => string | undefined
type Option = { action: Action; move: PuzzleMove }
const compare = new Intl.Collator('en', { numeric: true }).compare
const byChoice = (view: View) => (a: { action: Action }, b: { action: Action }) =>
  compare(a.action.key, b.action.key)

function groupBy<T>(entries: T[], key: (entry: T) => string) {
  const groups = new Map<string, T[]>()
  for (const entry of entries) {
    const k = key(entry)
    const group = groups.get(k)
    if (group) group.push(entry)
    else groups.set(k, [entry])
  }
  return groups
}

// Replay facts describe what happened. They need not identify a unique
// button. Only tag residual collisions, after resolving board and deck copies.
// Persist only an opaque reference. The portable rule identity used to
// distinguish copies stays private to the solver.
function distinguish(view: View, options: Option[], at: ReturnType<typeof locations>, legacy = false) {
  const groups = groupBy(options, o => stableJSON(o.move))
  for (const group of groups.values()) {
    if (group.length <= 1) continue
    const variants = groupBy(group, ({ action: a }) => stableJSON([
      a.kind, a.id, a.pickPurpose, a.mode, a.dynamic, a.trigger, a.abilityMode, a.abilityIndex,
      a.answer, a.server, a.subIndex, a.access, a.accessSource, a.deckPosition,
      ...[a.card, a.target, a.triggerSubject, a.accessUid].map(uid => uid && at.get(uid)),
      ...(legacy ? [a.message, a.labelMessage ?? a.label] : [a.key]),
    ]))
    for (const [identity, copies] of variants) {
      // Identical public choices can still represent different private copies.
      // Number only those twins, in portable copy order. A changed count invalidates
      // the reference instead of silently shifting it to a different copy.
      copies.sort(byChoice(view))
      copies.forEach(({ move }, i) => {
        move.variant = createHash('sha256').update(identity + '/' + copies.length + '/' + i).digest('hex').slice(0, 32)
      })
    }
  }
}

// A puzzle stores the same facts as a replay, with portable card references.
// The actual tape retains the live UIDs for highlighting cards on the board.
export function puzzleOptions(view: View, mode?: Mode) {
  return portable(view, view.actions.map(action => ({
    action, record: playedMove(view, action.key, {}, view.side, mode?.(action.key)),
  })))
}

function numberPrivatePicks(view: View, options: Option[]) {
  // Private picks can reveal a print without a trackable board slot. Only
  // disambiguate those that still collide after resolving visible copies.
  const groups = new Map<string, { action: Action; target: { uid?: string } }[]>()
  for (const { action, move } of options) {
    if (action.kind !== 'select' && !action.cardPick) continue
    const target = move.kind === 'install' ? move.card : move.kind === 'select' ? move.targets[0] : undefined
    if (!target || !('id' in target) || target.id !== action.id || target.uid) continue
    const key = stableJSON(move)
    const group = groups.get(key) ?? []
    group.push({ action, target })
    groups.set(key, group)
  }

  for (const group of groups.values()) {
    if (group.length < 2) continue
    // Use the disclosed top-of-deck position, or number only the matching
    // copies in portable copy order. The latter reveals no deck position and
    // is independent of UI sorting, unrelated buttons and wire generations.
    group.sort(byChoice(view))
    group.forEach(({ action, target }, i) => {
      target.uid = action.deckPosition ? 'top.' + action.deckPosition : 'pick.' + (i + 1)
    })
  }
}

function portable<T extends { action: Action; record: PlaybackMove }>(view: View, entries: T[]) {
  const options: (T & { move: PuzzleMove })[] = entries.map(entry => ({ ...entry, move: entry.record }))
  let at: Map<string, string> | undefined
  for (const [json, group] of groupBy(options, o => withoutUIDs(o.record))) {
    if (group.length === 1) {
      group[0].move = JSON.parse(json)
      continue
    }
    const slots = at ??= locations(view)
    for (const option of group)
      option.move = JSON.parse(JSON.stringify(option.record, (key, value) => key === 'uid' ? slots.get(value) : value))
    numberPrivatePicks(view, group)
    distinguish(view, group, slots)
  }
  return options
}

// Price only the indicated rows, using the same quote as the board. The
// feasible subsets of a long subroutine list need never be enumerated.
export function puzzleBreaks(view: View, subs: number[]) {
  return portable(view, view.actions.flatMap(action => {
    const quote = action.breakQuote
    if (!quote || !canBreak(quote, subs)) return []
    const plan: MovePlan = { breakPlan: { ice: quote.ice, subs } }
    return [{ action, plan, record: playedMove(view, action.key, plan) }]
  }))
}

export function matchMove(view: View, step: PlaybackMove | undefined, where?: string, options = puzzleOptions(view)) {
  const matches = options.filter(o => isDeepStrictEqual(o.move, step))
  if (matches.length === 1) return matches[0]
  // Previously published puzzles distinguished residual collisions with a
  // digest of English captions. Read those references without writing new ones.
  if (!matches.length && step && 'variant' in step && step.variant) {
    const legacy = options.map(o => {
      const { variant, ...move } = o.move
      return { ...o, move }
    })
    distinguish(view, legacy, locations(view), true)
    const found = legacy.filter(o => isDeepStrictEqual(o.move, step))
    if (found.length === 1) return options.find(o => o.action === found[0].action)
  }
  if (where === undefined) return
  const ambiguous = matches.length || options.some(({ move: { variant, ...fact } }) => variant && isDeepStrictEqual(fact, step))
  const problem = !step ? 'Incomplete solution' : ambiguous ? 'Ambiguous move' : 'Unknown move'
  const choices = options.map(o => decisionLabel(view, o.action) + ' · ' + JSON.stringify(o.move))
  throw Error(where + ' · ' + problem + '. Choose from\n' + choices.join('\n'))
}

export function controlChoice(view: View, step: PuzzleMove | undefined, where?: string, mode?: Mode) {
  function invalid(problem: string) {
    if (where !== undefined) throw Error(where + ' · ' + problem)
    return undefined
  }
  if (step?.bundle) {
    const { bundle, ...base } = step
    const options = puzzleOptions(view, mode)
    const choice = matchMove(view, base, where, options)
    if (!choice) return
    const { action } = choice
    let plan
    try { plan = bundlePlan(view, action, bundle, options) }
    catch (error) {
      if (!(error instanceof InvalidInstall || error instanceof InvalidDiscard || error instanceof InvalidPick)) throw error
      return invalid(error.message)
    }
    if (!plan) return invalid('Invalid selection')
    return { action, move: step, record: playedMove(view, action.key, plan, view.side, mode?.(action.key)), plan }
  }
  if (step?.kind === 'pause' || step?.kind === 'timing' || step?.kind === 'cancel-order') {
    const key = step.kind === 'cancel-order' ? 'cancel-order' : step.kind === 'timing' ? 'stop/' + step.window + '/' + step.policy
      : pauseSettings[step.when].key
    if (!isDeepStrictEqual(puzzlePause(view, key), step)) return invalid('Invalid timing change')
    const action: Action = { key, kind: step.kind, ...labeled(moveMessage(step)) }
    return { action, move: step, record: step, plan: undefined }
  }
  if (step?.kind === 'pay') {
    // Match the first-source key, then check the full allocation against
    // this offer. Another line may have spent some of these credits already.
    const first = view.actions.find(a => a.mode === step.credits)
    const accounts = view.funding?.sources.filter(s => s.assigned === undefined)
    if (!first || !accounts?.length || step.remaining && accounts.length !== step.remaining.length + 1)
      return invalid('Invalid payment')
    const shares = [step, ...step.remaining ?? []]
    const slots = locations(view)
    for (const [i, { source }] of shares.entries()) {
      if (source && 'uid' in source && source.uid !== undefined &&
          source.uid !== slots.get(accounts[i].uid ?? '')) return invalid('Invalid payment')
    }
    const fundingPlan = step.remaining && view.funding && orderedFundingPlan(view.funding, shares.map((s, i) => ({
      source: accounts[i].uid ?? accounts[i].kind, amount: s.credits,
    })))
    if (step.remaining && !fundingPlan) return invalid('That action is unavailable')
    const plan = fundingPlan ? { fundingPlan } : undefined
    const record = playedMove(view, first.key, plan)
    if (withoutUIDs(record) !== withoutUIDs(step)) return invalid('Invalid payment')
    return { action: first, plan, record, move: step }
  }
}

export function puzzleChoice(view: View, step: PuzzleMove | undefined, where: string, mode?: Mode) {
  const special = controlChoice(view, step, where, mode)
  if (special) return special
  const options = puzzleOptions(view, mode)
  let plan: MovePlan | undefined
  if (step?.kind === 'break' && !options.some(o => isDeepStrictEqual(o.move, step))) {
    const matches = puzzleBreaks(view, step.subroutines).filter(o => isDeepStrictEqual(o.move, step))
    if (matches.length === 1) return matches[0]
  }
  if (view.programInstall && view.focus?.id && step?.kind === 'select' && step.purpose === 'trash' && step.targets.length) {
    // Resolve each portable copy using the original replacement menu.
    const source = { id: view.focus.id }
    const normalized = options.map(o => o.move.kind === 'select'
      ? { ...o, move: { ...o.move, source } } : o)
    const picks = step.targets.map(target => matchMove(view, { ...step,
      purpose: 'replace', targets: [target] }, where, normalized)!)
    plan = { trashInstalled: picks.map(p => p.action.card!) }
    return { ...picks[0], move: step, record: playedMove(view, picks[0].action.key, plan), plan }
  }
  return { ...matchMove(view, step, where, options)!, plan }
}

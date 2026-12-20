import { puzzleIdentity } from '../engine/puzzleChoices.ts'
import { isDeepStrictEqual } from 'node:util'
import { createHash } from 'node:crypto'
import { decisionLabel, runIce } from '../decisionLabels.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { labeled } from '../engine/messages.ts'
import type { Match } from '../engine.ts'
import { pauseSettings } from '../engine/timing.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { positionCopies } from './locations.ts'
import { matchesBoard } from './conditions.ts'
import { InvalidInstall, InvalidDiscard, InvalidPick } from '../engine/errors.ts'
import { bundlePlan } from './bundle.ts'
import { puzzleCommand, puzzleTurn, type PublishedPuzzle, type PuzzleDecision, type PuzzleLine, type PuzzleMoment, type PuzzleMove, type PuzzlePlans } from './types.ts'
import { stableJSON } from '../stableJSON.ts'
import { puzzlePause, puzzlePayment, withoutUIDs } from './recording.ts'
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
  compare(puzzleIdentity(view, a.action.key) ?? a.action.key, puzzleIdentity(view, b.action.key) ?? b.action.key)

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
      ...(legacy ? [a.message, a.labelMessage ?? a.label] : [puzzleIdentity(view, a.key) ?? a.key]),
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

function matchMove(view: View, step: PlaybackMove | undefined, where?: string, options = puzzleOptions(view)) {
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

// A version change belongs to the recording, never to the player's command.
export function replayPuzzleMove(game: Match, step: PuzzleMove) {
  if (step?.resumeTiming) game.resumeTiming(step.resumeTiming)
  return puzzleCommand(step)
}

function controlChoice(view: View, step: PuzzleMove | undefined, where?: string, mode?: Mode) {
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
  if (step?.kind === 'pay' && step.remaining) {
    // Match the first-source key, then check the full allocation against
    // this offer. Another line may have spent some of these credits already.
    const first = view.actions.find(a => a.mode === step.credits)
    const accounts = view.funding?.sources.filter(s => s.assigned === undefined)
    if (!first || !accounts || accounts.length !== step.remaining.length + 1) return invalid('Invalid payment')
    const choice = puzzlePayment(view, first.key, [step, ...step.remaining].map((s, i) => ({
      source: accounts[i].uid ?? accounts[i].kind, amount: s.credits,
    })))
    if (!choice) return invalid('That action is unavailable')
    if (!isDeepStrictEqual(choice.move, step)) return invalid('Invalid payment')
    return choice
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

export function puzzleLine(p: PublishedPuzzle, index: number): PuzzleLine {
  const line = index === 0 ? p : p.alternatives?.[index - 1]
  if (!line) throw Error('Missing opponent line in ' + p.id)
  return line
}

// Save only the scripts. Recorded solver moves never enter live play.
export function puzzlePlan(p: PublishedPuzzle, tieBreak: number, recording = false): PuzzlePlans | undefined {
  const scripts = [p, ...(p.alternatives ?? [])].map(({ decisions, replies, preferWhen, defense }) => ({
    ...(p.decisions ? { decisions: decisions ?? [], replies: [] } : { replies: replies ?? [], preferWhen }),
    ...(defense && { defense }),
  }))
  if (p.decisions) return { tieBreak, scripts, ...(recording && { recording: true }) }
  if (!scripts.some(script => script.replies.length)) return
  return { tieBreak, scripts }
}

// A defense can answer a new decision or a more specific condition.
// Restarting must never make it displace an equally applicable winning reply.
function planOrder(scripts: PuzzlePlans['scripts'], tieBreak: number) {
  return scripts.map((_, n) => (tieBreak + n) % scripts.length)
    .sort((a, b) => Number(!!scripts[a].defense) - Number(!!scripts[b].defense))
}

type FullBoard = () => View | undefined

function conditionBoard(fullBoard: FullBoard) {
  const board = fullBoard()
  if (!board?.corp.deckOrder || !board.runner.deckOrder) throw Error('Missing full board for puzzle condition')
  return board
}

// The seed survives import and publication. Follow the same ice if another
// copy is installed in front of it. Keep the original position for display.
function contextKey({ occurrence, offer, position, ...at }: PuzzleMoment) {
  return stableJSON(at.copy ? at : { ...at, position })
}

export function puzzleMoment(view: View, memory: Memory): PuzzleMoment {
  const { active, phase, run, focus, window } = view
  const at: PuzzleMoment = {
    turn: puzzleTurn(view, view.side === 'corp' ? 'runner' : 'corp'),
    active, phase, occurrence: 1,
    ...(phase === 'action' ? { clicks: view[active].clicks } : window && { window }),
    ...(run && { server: run.server }),
    ...(focus?.id && { focus: focus.id }),
    ...(phase === 'choice' && view.promptMessage && { question: view.promptMessage.key }),
  }
  const ice = runIce(view)
  if (ice?.id) at.ice = ice.id
  // A central encounter has no installed copy or position. Its design
  // and occurrence distinguish repeated visits without tracking hidden ice.
  if (ice && run && ice !== run.temporaryIce) {
    at.copy = ice.uid
    if (ice.rezzed) at.rezzed = true
    if (run.position > 0) at.position = run.position
  }
  const prior = memory.puzzle?.visits?.[contextKey(at)]
  if (prior) {
    if (view.puzzleApproach && prior.window === view.puzzleApproach) {
      at.occurrence = prior.occurrence
      at.offer = (prior.offer ?? 1) + 1
    } else at.occurrence = prior.occurrence + 1
  }
  return at
}

// Keep every continuation that made the same choice at this moment. A later
// decision, even on another turn, can distinguish those paths.
function recordedReply(view: View, { scripts, tieBreak, recording }: PuzzlePlans, memory: Memory, fullBoard: FullBoard, verify?: string) {
  const at = puzzleMoment(view, memory)
  const key = contextKey(at)
  const state = memory.puzzle ??= { line: tieBreak, next: 0 }
  delete state.used
  const candidates = state.candidates ?? planOrder(scripts, tieBreak).map(line => ({ line, next: 0 }))
  // Only the editor needs to count offers without a recorded reply. Bound
  // live checkpoints by the number of authored moments, even on a long run.
  if (!recording && !candidates.some(({ line }) => scripts[line].decisions!.some(rule => contextKey(rule.at) === key))) return
  const visits = state.visits ??= {}
  visits[key] = { occurrence: at.occurrence, offer: at.offer, window: view.puzzleApproach }
  let board: View | undefined
  let options: ReturnType<typeof puzzleOptions> | undefined
  function here(rule: PuzzleDecision) {
    return rule.at.offer === at.offer && contextKey(rule.at) === key &&
      (rule.at.occurrence === at.occurrence || rule.repeat && rule.at.occurrence < at.occurrence)
  }
  function match(rule: PuzzleDecision, index: number, preview: boolean) {
    if (!here(rule)) return
    // Let authors revisit the recorded choice when an edit blocked it.
    // Repetitions and publication always evaluate the live condition.
    if (!preview && rule.when && !matchesBoard(board ??= conditionBoard(fullBoard), rule.when)) return
    const move = rule.move && puzzleCommand(rule.move)
    const special = controlChoice(view, move)
    const action = special?.action ?? (move && matchMove(view, move, undefined, options ??= puzzleOptions(view))?.action)
    if (move && !action) return
    return { index, action, special, conditional: !!rule.when, resumeTiming: rule.move?.resumeTiming }
  }
  function response(line: number, next: number) {
    const rules = scripts[line].decisions!
    // On each path, a new decision takes precedence over repeating an old one.
    for (let i = next; i >= 0; i--) {
      if (!rules[i] || i < next && !rules[i].repeat) continue
      const found = match(rules[i], i, !!recording && i === next)
      if (found) return found
    }
  }
  const choices = candidates.flatMap(({ line, next }) => {
    const rule = response(line, next)
    const expected = scripts[line].decisions![next]
    return !rule && expected && here(expected) ? [] : [{ line, next, rule }]
  })
  // A newly inserted fork may leave several older paths to Architect. One
  // explicit delegation covers those implicit turns without consuming their
  // next, later decision. Without a delegation, only authored moves compete.
  const delegate = choices.some(c => c.rule && !c.rule.action)
  const choice = choices.find(c => c.rule?.conditional) ?? choices.find(c => c.rule || delegate)
  if (!choice) return
  const action = choice.rule?.action
  const special = choice.rule?.special
  const compatible = choices.filter(c => c.rule?.action?.key === action?.key && isDeepStrictEqual(c.rule?.special?.plan, special?.plan))
  state.candidates = compatible.map(({ line, next, rule }) => ({ line, next: next + Number(rule?.index === next) }))
  // A defense may share earlier replies with a winning line. Verify its
  // own cursor as long as its choices agree with the live selection.
  const tracked = verify ? compatible.findIndex(c => c.line === tieBreak) : 0
  if (tracked < 0) throw Error('Unreachable opponent plan in ' + verify)
  state.line = state.candidates[tracked].line
  state.next = state.candidates[tracked].next
  state.used = compatible[tracked].rule?.index
  return action && { action, special, resumeTiming: compatible[0].rule?.resumeTiming }
}

function selectLine(view: View, { scripts, tieBreak }: PuzzlePlans, fullBoard: FullBoard, verify?: string) {
  let board: View | undefined
  const options = puzzleOptions(view)
  let fallback
  for (const line of planOrder(scripts, tieBreak)) {
    const script = scripts[line]
    if (!script.replies.length) continue
    const where = verify && line === tieBreak ? verify + ' · reply 1' : undefined
    const move = script.replies[0].move
    const special = move.bundle ? controlChoice(view, move, where) : undefined
    const found = special ?? matchMove(view, move, where, options)
    if (!found) continue
    const choice = { line, action: found.action, special }
    if (script.preferWhen && matchesBoard(board ??= conditionBoard(fullBoard), script.preferWhen)) return choice
    if (script.defense && script.preferWhen) continue
    fallback ??= choice
  }
  return fallback
}

// Choose at the shared opening window. Later replies depend on the earlier
// ones having played. Normal Architect handles all unscripted decisions.
function plannedReply(view: View, plan: PuzzlePlans, memory: Memory, fullBoard: FullBoard, verify?: string) {
  if (view.active !== view.side || view.phase !== 'action') return
  const state = memory.puzzle
  if (state === null) return
  const reply = state ? plan.scripts[state.line].replies[state.next] : plan.scripts.find(s => s.replies.length)?.replies[0]
  const turn = puzzleTurn(view, view.side === 'corp' ? 'runner' : 'corp')
  if (!reply || reply.turn !== turn || reply.clicks !== view[view.side].clicks) return

  let action, special
  if (!state) {
    const choice = selectLine(view, plan, fullBoard, verify)
    if (verify && choice?.line !== plan.tieBreak) throw Error('Unreachable opponent plan in ' + verify)
    memory.puzzle = choice ? { line: choice.line, next: 1 } : null
    action = choice?.action
    special = choice?.special
  } else {
    const where = verify && verify + ' · reply ' + (state.next + 1)
    special = reply.move.bundle ? controlChoice(view, reply.move, where) : undefined
    action = special?.action ?? matchMove(view, reply.move, where)?.action
    state.next = action ? state.next + 1 : -1
  }
  return action && { action, special, resumeTiming: undefined }
}

export function puzzleReply(view: View, plan: PuzzlePlans | undefined, memory: Memory, fullBoard: FullBoard, verify?: string) {
  if (!plan || view.decision !== view.side) return
  const reply = plan.scripts[0].decisions ? recordedReply : plannedReply
  const selected = reply(view, plan, memory, fullBoard, verify)
  if (!selected) return
  const { action, special } = selected
  if (action.kind !== 'pause' && action.kind !== 'timing' && action.kind !== 'cancel-order')
    rememberAction(observeDecision(view, 'hard', memory, undefined, false), action, memory)
  return { key: action.key, plan: special?.plan, move: special?.move, record: special?.record, resumeTiming: selected.resumeTiming }
}

import { isDeepStrictEqual } from 'node:util'
import { decisionLabel } from '../decisionLabels.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { labeled } from '../engine/messages.ts'
import type { Match } from '../engine.ts'
import { parseStop } from '../engine/timing.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { serverZones } from '../engine/state.ts'
import { pilePositions } from '../puzzles/locations.ts'
import { matchesBoard } from '../puzzles/conditions.ts'
import { puzzleTurn, type PublishedPuzzle, type PuzzleDecision, type PuzzleLine, type PuzzleMoment, type PuzzleMove, type PuzzlePlans } from '../puzzles/types.ts'
import { jsonEncoder, stableJSON } from '../stableJSON.ts'
import type { Action, Face, MovePlan, View } from '../types.ts'

// Match UIDs change with the puzzle seed. When the print alone can't
// distinguish two legal plays, use the copy's location in the solver's view.
function locations(v: View) {
  const at = new Map<string, string>()
  function zone(name: string, cards: Face[]) {
    for (const { face, path } of pilePositions(cards)) {
      at.set(face.uid, name + '.' + path.map(step => step.position).join('.hosted.'))
    }
  }
  for (const s of v.servers) for (const name of serverZones) zone(s.id + '.' + name, s[name])
  zone('rig', v.rig)
  zone('hq', v.corp.hand)
  zone('grip', v.runner.hand)
  zone('archives', v.corp.discard)
  zone('heap', v.runner.discard)
  for (const side of ['corp', 'runner'] as const) {
    zone(side + '.scored', v[side].scored)
    zone(side + '.other', v[side].other)
    zone(side + '.identity', [v[side].identity])
  }
  return at
}

type Mode = (key: string) => string | undefined
const withoutUIDs = jsonEncoder(key => key === 'uid')
export const withoutCopyIds = (record: PlaybackMove): PlaybackMove => JSON.parse(withoutUIDs(record))

// A puzzle stores the same facts as a replay, with portable card references.
// The actual tape retains the live UIDs for highlighting cards on the board.
export function puzzleOptions(view: View, mode?: Mode) {
  const options = portable(view, view.actions.map(action => ({
    action, record: playedMove(view, action.key, {}, view.side, mode?.(action.key)),
  })))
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
    // copies in engine offer order. The latter reveals no deck position and
    // is independent of UI sorting, unrelated buttons and wire generations.
    const index = (a: Action) => Number(a.key.split('.')[1])
    group.sort((a, b) => index(a.action) - index(b.action))
    group.forEach(({ action, target }, i) => {
      target.uid = action.deckPosition ? 'top.' + action.deckPosition : 'pick.' + (i + 1)
    })
  }
  return options
}

function portable<T extends { action: Action; record: PlaybackMove }>(view: View, entries: T[]) {
  const counts = new Map<string, number>()
  const options = entries.map(entry => {
    const json = withoutUIDs(entry.record)
    counts.set(json, (counts.get(json) ?? 0) + 1)
    return { entry, json }
  })
  let at: Map<string, string> | undefined
  return options.map(({ entry, json }) => {
    if (counts.get(json)! > 1) {
      const slots = at ??= locations(view)
      json = JSON.stringify(entry.record, (key, value) => key === 'uid' ? slots.get(value) : value)
    }
    const move: PlaybackMove = JSON.parse(json)
    return { ...entry, move }
  })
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
  if (where === undefined) return
  const problem = !step ? 'Incomplete solution' : matches.length ? 'Ambiguous move' : 'Unknown move'
  const choices = options.map(o => decisionLabel(view, o.action) + ' · ' + JSON.stringify(o.move))
  throw Error(where + ' · ' + problem + '. Choose from\n' + choices.join('\n'))
}

// Pauses change which decisions the solver will see. Record the desired
// state so editing an earlier step can't silently invert a toggle.
export function puzzlePause(view: View, key: string): PlaybackMove | undefined {
  const actor = view.side
  if (view.winner || view.decision !== actor) return
  if (key === 'review-programs' && actor === 'runner')
    return { kind: 'pause', actor, when: 'program', enabled: !view.reviewPrograms }
  if (key === 'hold') return { kind: 'pause', actor, when: 'next', enabled: !view.holding }
  if (key === 'windows') return { kind: 'pause', actor, when: 'all', enabled: !view.manualWindows }
  const stop = parseStop(key, actor)
  if (stop && view.stops && !view.manualWindows && (view.stops[stop.name] ?? 'smart') !== stop.mode)
    return { kind: 'timing', actor, window: stop.name, policy: stop.mode }
}

// A version change belongs to the recording, never to the player's command.
export function replayPuzzleMove(game: Match, step: PuzzleMove) {
  if (!step?.resumeTiming) return step
  const { resumeTiming, ...move } = step
  game.resumeTiming(resumeTiming)
  return move
}

export function puzzleChoice(view: View, step: PlaybackMove | undefined, where: string, mode?: Mode) {
  if (step?.kind === 'pause' || step?.kind === 'timing') {
    const key = step.kind === 'timing' ? 'stop/' + step.window + '/' + step.policy
      : step.when === 'program' ? 'review-programs' : step.when === 'next' ? 'hold' : 'windows'
    if (!isDeepStrictEqual(puzzlePause(view, key), step)) throw Error(where + ' · Invalid timing change')
    const action: Action = { key, kind: step.kind, ...labeled(moveMessage(step)) }
    return { action, move: step, record: step, plan: undefined }
  }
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
  if (step?.kind === 'pay' && step.remaining) {
    // Match the ordinary first-source key, then verify the complete
    // portable split without enumerating every possible allocation.
    const { remaining, ...first } = step
    const selected = matchMove(view, first, where, options)!
    const accounts = view.funding!.sources.filter(s => s.assigned === undefined)
    if (accounts.length !== remaining.length + 1) throw Error(where + ' · Invalid payment')
    plan = { fundingPlan: [first, ...remaining].map((s, i) => ({
      source: accounts[i].uid ?? accounts[i].kind, amount: s.credits,
    })) }
    const record = playedMove(view, selected.action.key, plan)
    if (!isDeepStrictEqual(withoutCopyIds(record), step)) throw Error(where + ' · Invalid payment')
    return { ...selected, move: step, record, plan }
  }
  return { ...matchMove(view, step, where, options)!, plan }
}

export function puzzleLine(p: PublishedPuzzle, index: number): PuzzleLine {
  const line = index === 0 ? p : p.alternatives?.[index - 1]
  if (!line) throw Error('Missing opponent line in ' + p.id)
  return line
}

// Save only the scripts. The winning solver moves never enter live play.
export function puzzlePlan(p: PublishedPuzzle, tieBreak: number, recording = false): PuzzlePlans | undefined {
  if (p.decisions) {
    const scripts = [p, ...(p.alternatives ?? [])].map(({ decisions }) => ({ decisions: decisions ?? [], replies: [] }))
    return { tieBreak, scripts, ...(recording && { recording: true }) }
  }
  const scripts = [p, ...(p.alternatives ?? [])].map(({ replies, preferWhen }) => ({ replies: replies ?? [], preferWhen }))
  if (!scripts.some(script => script.replies.length)) return
  return { tieBreak, scripts }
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
  const ice = run?.ice && view.servers.flatMap(s => s.ice).find(c => c.uid === run.ice)
  if (ice && run) {
    at.copy = ice.uid
    if (ice.id) at.ice = ice.id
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
  const candidates = state.candidates ?? scripts.map((_, n) => ({ line: (tieBreak + n) % scripts.length, next: 0 }))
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
    const action = rule.move && matchMove(view, rule.move, undefined, options ??= puzzleOptions(view))?.action
    if (rule.move && !action) return
    return { index, action, conditional: !!rule.when }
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
  const compatible = choices.filter(c => c.rule?.action?.key === action?.key)
  state.candidates = compatible.map(({ line, next, rule }) => ({ line, next: next + Number(rule?.index === next) }))
  state.line = state.candidates[0].line
  state.next = state.candidates[0].next
  state.used = compatible[0].rule?.index
  if (verify && state.line !== tieBreak) throw Error('Unreachable opponent plan in ' + verify)
  return action
}

function selectLine(view: View, { scripts, tieBreak }: PuzzlePlans, fullBoard: FullBoard, verify?: string) {
  let board: View | undefined
  const options = puzzleOptions(view)
  let fallback
  for (let i = 0; i < scripts.length; i++) {
    const line = (tieBreak + i) % scripts.length
    const script = scripts[line]
    if (!script.replies.length) continue
    const where = verify && line === tieBreak ? verify + ' · reply 1' : undefined
    const found = matchMove(view, script.replies[0].move, where, options)
    if (!found) continue
    const choice = { line, action: found.action }
    if (script.preferWhen && matchesBoard(board ??= conditionBoard(fullBoard), script.preferWhen)) return choice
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

  let action
  if (!state) {
    const choice = selectLine(view, plan, fullBoard, verify)
    if (verify && choice?.line !== plan.tieBreak) throw Error('Unreachable opponent plan in ' + verify)
    memory.puzzle = choice ? { line: choice.line, next: 1 } : null
    action = choice?.action
  } else {
    action = matchMove(view, reply.move, verify && verify + ' · reply ' + (state.next + 1))?.action
    state.next = action ? state.next + 1 : -1
  }
  return action
}

export function puzzleReply(view: View, plan: PuzzlePlans | undefined, memory: Memory, fullBoard: FullBoard, verify?: string) {
  if (!plan || view.decision !== view.side) return
  const reply = plan.scripts[0].decisions ? recordedReply : plannedReply
  const action = reply(view, plan, memory, fullBoard, verify)
  if (!action) return
  rememberAction(observeDecision(view, 'hard', memory, undefined, false), action, memory)
  return action.key
}

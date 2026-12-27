import { isDeepStrictEqual } from 'node:util'
import { runIce } from '../decisionLabels.ts'
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import type { View } from '../types.ts'
import { matchesBoard } from './conditions.ts'
import { puzzleCommand, puzzleTurn, type PublishedPuzzle, type PuzzleDecision, type PuzzleLine, type PuzzleMoment, type PuzzlePlans } from './types.ts'
import { stableJSON } from '../stableJSON.ts'
import { controlChoice, matchMove, puzzleOptions } from './choices.ts'
export { puzzleOptions, puzzleBreaks, puzzleChoice, replayPuzzleMove } from './choices.ts'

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

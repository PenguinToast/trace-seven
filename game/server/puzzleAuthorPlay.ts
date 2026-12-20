import { puzzlePause, puzzleSelection, replyOption } from '../puzzles/recording.ts'
import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { catalogKey, msg, type Message } from '../engine/messages.ts'
import { moveMessage } from '../engine/playbackMove.ts'
import { isPreferenceKey } from '../engine/timing.ts'
import { boardMoveKey, sides, type BoardPlan } from '../protocol.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { currentSolutionVersion, puzzleTurn, type PuzzleMove } from '../puzzles/types.ts'
import { authorLines, hasRecording, withLines, type AuthorInput, type AuthorResult, type AuthorState, type OpponentStep } from '../puzzles/author.ts'
import { matchesBoard } from '../puzzles/conditions.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { boardMoves, runnerShortcut } from '../boardMoves.ts'
import { InvalidPick } from '../engine/errors.ts'
import { privateBoard, withoutPreparation } from './model.ts'
import { puzzleBreaks, puzzleChoice, puzzleMoment, puzzleOptions, puzzlePlan, puzzleReply, replayPuzzleMove } from '../puzzles/moves.ts'
import { checkAuthoredSolution, validateDraft } from './puzzleValidation.ts'
import type { Action, MovePlan, Side, View } from '../types.ts'
import { decisionKey, parseMove } from './boardMove.ts'
import { Invalid, check, isRecord } from './validation.ts'

// A fresh Match per request. Undo only needs the shorter list of portable moves.
// Opponent decisions have separate portable addresses. Only this private
// author endpoint can return the offer and full board at such an address.
export function puzzleAuthorPlay(input: unknown): AuthorResult {
  check(isRecord(input) && isRecord(input.puzzle))
  const { mode } = input
  check(mode === 'edit' || mode === 'preview' || mode === 'record')
  const index = input.line ?? 0
  const { stop, capture } = input
  check(typeof index === 'number' && Number.isInteger(index) && index >= 0 && index < 8)
  check(stop === undefined || (typeof stop === 'number' && Number.isInteger(stop) && stop >= 0 && stop <= 400))
  check(capture === undefined || typeof capture === 'boolean')
  check(!index || input.moves === undefined)
  const puzzle = validateDraft({ ...input.puzzle, moves: input.moves ?? input.puzzle.moves ?? [] })
  const lines = authorLines(puzzle)
  const selected = lines[index]
  check(selected)
  const { moves, decisions, replies } = selected
  if (!hasRecording(selected) && lines.length === 1) puzzle.solutionVersion = currentSolutionVersion
  let action: AuthorInput['action']
  if (input.action !== undefined) {
    check(mode === 'record' && isRecord(input.action))
    const { key, plan = {} } = input.action
    check(typeof key === 'string' && isRecord(plan))
    check(decisionKey.test(key) ||
      (!Object.keys(plan).length && (key === 'cancel-order' || isPreferenceKey(key, puzzle.side))))
    action = parseMove(puzzle.side, { ...plan, key: boardMoveKey(key, plan as BoardPlan) })
    check(!action.plan?.keepTurnPass && !action.plan?.passOnApproach && !action.plan?.reverseGroups)
  }
  const side = puzzle.side
  const { corp, runner } = puzzleDecks(puzzle)
  const game = new Match(puzzleSeed(puzzle), corp, runner, undefined, { ...puzzle, replay: true })
  // Drafts have no saved match to read. Capture captions during the existing
  // replay, before the rolling window drops them. An opponent offer can switch
  // the displayed seat, so never combine the two private transcripts.
  const logs = mode === 'record' && input.includeLog === true ? {
    corp: game.transcript.project('corp').logMessages,
    runner: game.transcript.project('runner').logMessages,
  } : undefined
  function apply(actor: Side, key: string, plan?: MovePlan) {
    game.apply(actor, key, plan)
    if (logs) for (const viewer of sides) {
      const { logCount, logMessages } = game.transcript.project(viewer)
      const added = logCount - logs[viewer].length
      if (added > 0) logs[viewer].push(...logMessages.slice(-added))
    }
  }
  const seat = () => {
    const view = withoutPreparation(privateBoard(game.project(side, false), side))
    // The puzzle format records an approach and the ensuing window separately.
    for (const a of view.actions) delete a.passOnApproach
    return view
  }
  const memory: Memory = game.publicQuestions ? {} : { legacyPriority: true }
  let validCount = 0
  const line = moves.slice()
  const steps: OpponentStep[] = []
  const states: AuthorState[] = []
  function before(v: View, action?: Action): AuthorState {
    const ice = v.run?.ice
    const card = action?.id ?? v.focus?.id ??
      (ice ? v.servers.find(s => s.id === v.run?.server)?.ice.find(c => c.uid === ice)?.id : undefined)
    return { turn: puzzleTurn(v, side), active: v.active, corp: v.corp.credits, runner: v.runner.credits, card }
  }
  let offer: AuthorResult['offer']
  // Keep the selected line editable even if a changed condition blocks
  // this opening. Verification below uses the real rules and all rivals.
  const plan = puzzlePlan(withLines(puzzle, [{
    moves, replies, decisions: replies?.length ? undefined : decisions ?? [],
  }]), 0, true)
  const output = (verified = false, error?: Message): AuthorResult => ({
    view: mode === 'edit' ? game.project('omni') : offer ? withoutPreparation(game.project(game.actingSeat)) : seat(),
    ...(logs && { log: logs[offer ? game.actingSeat : side] }),
    solutionVersion: puzzle.solutionVersion, moves: line, validCount, verified, ...(error ? { error } : {}),
    ...(steps.length || offer ? { steps, offer } : {}),
    ...(states.length ? { states } : {}),
  })
  if (mode === 'edit' || mode === 'preview') return output()
  if (game.winner) return output(false, msg('The opening position is already over.'))

  let opponentDecisions = 0
  function reply() {
    while (!game.winner && game.actingSeat !== side) {
      if (game.publicQuestions) delete memory.legacyPriority
      const v = game.project(game.actingSeat)
      const at = puzzleMoment(v, memory)
      const next = memory.puzzle?.next ?? 0
      const picked = puzzleReply(v, plan, memory, () => game.project('omni'))
      const rule = replies?.length ? (picked ? next : undefined) : memory.puzzle?.used
      const key = picked?.key ?? choose(v, 'hard', memory, undefined, false)
      const selection = v.reaction?.queued?.length || v.actions.some(a =>
        a.discardCount || a.serverInstall || a.programInstall || a.breakQuote ||
        a.runTargets?.length || a.iceHosts?.length || a.rigHosts?.length || a.gripPump)
      if (rule !== undefined || v.actions.length > 1 || selection) {
        const actionTaken = v.actions.find(a => a.key === key)
        const when = rule === undefined ? undefined : decisions?.[rule]?.when
        const recorded = picked?.move && replyOption(picked.move, v, key, picked.plan)
        const step: OpponentStep = {
          after: validCount, at, rule, caption: recorded?.caption ?? (actionTaken ? decisionMessage(v, actionTaken) : msg('Architect')),
          state: before(v, actionTaken),
          ...(when && !matchesBoard(game.project('omni'), when) ? { mismatch: true } : {}),
        }
        const inspect = !action && !capture && stop === steps.length && validCount === moves.length
        const pause = capture && rule === undefined && (action ? validCount > moves.length :
          validCount === moves.length && steps.length >= Number(stop ?? 0))
        if (inspect || pause) {
          const options = puzzleOptions(v)
          offer = { step, board: game.project('omni'), selected: key,
            options: options.map(({action, move}) => ({key: action.key, move, caption: decisionMessage(v, action)})) }
          if (recorded) {
            offer.selected = recorded.key
            offer.options.unshift(recorded)
          }
          if (game.needsTimingUpgrade()) offer.resumeTiming = currentSolutionVersion
          return
        }
        steps.push(step)
      }
      if (picked?.resumeTiming) game.resumeTiming(picked.resumeTiming)
      for (const step of boardMoves(game, key, picked?.plan)) {
        check(++opponentDecisions + validCount <= 400, 'Invalid puzzle')
        apply(v.side, step.key, step.plan)
      }
    }
  }
  const lookup = (key: string) => game.playbackMode(side, key)
  function play(move: PuzzleMove, append?: { key: string; plan?: MovePlan }) {
    const label = 'Step ' + (validCount + 1)
    if (game.winner) throw Error(label + ' · The game is already over.')
    check(!append || line.length < 300, 'A solution can have up to 300 decisions.')
    const v = seat()
    const { action, plan, record } = puzzleChoice(v, replayPuzzleMove(game, move), label, lookup)
    // Fail before changing the board if encoding would substitute another
    // legal action or lose any part of the player's selection.
    check(!append || action.key === append.key && isDeepStrictEqual(plan ?? {}, append.plan ?? {}), 'That action is unavailable')
    if (append && game.resumeTiming()) move = { ...move, resumeTiming: currentSolutionVersion }
    apply(side, action.key, plan)
    const state = before(v, action)
    if (move.bundle) state.caption = moveMessage(record)
    else if (move.variant) state.caption = decisionMessage(v, action)
    states.push(state)
    validCount++
    if (append) line.push(move)
    reply()
  }

  // Match a wire key to the same portable choice the checker will replay.
  // It adds slot IDs for identical copies only when required.
  function append(key: string, plan: MovePlan = {}) {
    if (offer) return
    const v = seat()
    const options = puzzleOptions(v, lookup)
    const choice = options.find(o => o.action.key === key)
    if (!choice) throw Error('Choose a current board action.')
    if (!Object.keys(plan).length) return play(choice.move, { key })
    if (plan.breakPlan && !choice.action.paidSub) {
      const { ice, subs } = plan.breakPlan
      const selected = puzzleBreaks(v, subs).find(o => o.action.key === key && o.action.breakQuote?.ice === ice)
      check(selected, 'Invalid selection of subroutines')
      // Preserve the compact partial-break format where it uniquely
      // addresses this key. A complete break can collide with a different
      // automatic-break action, in which case retain the exact plan.
      if (!options.some(o => isDeepStrictEqual(o.move, selected.move))) return play(selected.move, { key, plan })
    }
    const move = puzzleSelection(v, key, plan, options.map(o => ({ key: o.action.key, move: o.move })))
    check(move, 'Invalid card selection')
    play(move, { key, plan })
  }

  function record({ key, plan = {} }: NonNullable<AuthorInput['action']>) {
    if (game.winner) throw Error('The game is already over.')
    const initial = seat()
    const pause = puzzlePause(initial, key)
    if (pause) return play(pause, { key, plan })
    const first = initial.actions.find(a => a.key === key)
    if (!first) throw Error('Choose a current board action.')
    if (runnerShortcut(plan)) {
      const before = opponentDecisions
      for (const step of boardMoves(game, key, plan)) {
        append(step.key, step.plan)
        if (offer || opponentDecisions !== before) break
      }
      return
    }
    // The Archives scope is a single instruction, not a series of picks.
    if (plan.pickKeys && first.mode !== 'skip-faceup') {
      const pick = game.plannedPicks(side, plan.pickKeys)
      const before = opponentDecisions
      for (let step = 0; !game.winner && !offer && opponentDecisions === before; step++) {
        const index = pick(step)
        if (index < 0) break
        append(game.wireKey(index))
      }
      return
    }
    append(key, plan)
  }

  try {
    reply()
    for (const move of moves) play(move)
    if (action) record(action)
    if (!offer && (game.winner === side || selected.defense)) {
      // Verify with the same bounded playback used to publish an edition.
      // Keep no demonstration in the shared cache.
      lines[index] = { ...selected, moves: line }
      try { checkAuthoredSolution(withLines(puzzle, lines), puzzle.id, index) }
      catch (error) {
        if (selected.defense && !(error instanceof Invalid))
          return output(false, msg('Check the conditions and replay this line.'))
        throw error
      }
      return output(true)
    }
    if (game.winner) return output(false, msg('Goal missed'))
    return output()
  } catch (e) {
    if (offer) return output()
    if (game.winner === side && !(e instanceof Invalid) && (decisions || replies?.length))
      return output(false, msg('This win did not reach every reply. Check the conditions and replay the line.'))
    if (validCount < line.length)
      return output(false, msg('Step {0} · {1} is no longer available.', validCount + 1, moveMessage(line[validCount])))
    return output(false, e instanceof Invalid || e instanceof InvalidPick ? msg(catalogKey(e.message)) : msg('That action is unavailable'))
  }
}

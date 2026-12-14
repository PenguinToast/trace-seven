import { puzzlePause, puzzlePayment, replyOption, withoutCopyIds } from '../puzzles/recording.ts'
import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { msg, type Message } from '../engine/messages.ts'
import { moveMessage } from '../engine/playbackMove.ts'
import { isPreferenceKey } from '../engine/timing.ts'
import { boardMoveKey, type BoardPlan } from '../protocol.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { currentSolutionVersion, puzzleTurn, type PuzzleMove } from '../puzzles/types.ts'
import { authorLines, hasRecording, withLines, type AuthorInput, type AuthorResult, type AuthorState, type OpponentStep } from '../puzzles/author.ts'
import { matchesBoard } from '../puzzles/conditions.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { stableJSON } from '../stableJSON.ts'
import { gripBreakMoves } from './gripBreak.ts'
import { privateBoard, withoutPreparation } from './model.ts'
import { puzzleBreaks, puzzleChoice, puzzleMoment, puzzleOptions, puzzlePlan, puzzleReply, replayPuzzleMove } from '../puzzles/moves.ts'
import { checkAuthoredSolution, validateDraft } from './puzzleValidation.ts'
import type { Action, MovePlan, View } from '../types.ts'
import { parseMove } from './boardMove.ts'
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
    check(/^\d+\.\d+$/.test(key) ||
      (!Object.keys(plan).length && isPreferenceKey(key, puzzle.side)))
    action = parseMove(puzzle.side, { ...plan, key: boardMoveKey(key, plan as BoardPlan) })
    check(!action.plan?.keepTurnPass && !action.plan?.passOnApproach)
  }
  const side = puzzle.side
  const { corp, runner } = puzzleDecks(puzzle)
  const game = new Match(puzzleSeed(puzzle), corp, runner, undefined, { ...puzzle, replay: true })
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
    solutionVersion: puzzle.solutionVersion, moves: line, validCount, verified, ...(error ? { error } : {}),
    ...(steps.length || offer ? { steps, offer } : {}),
    ...(states.length ? { states } : {}),
  })
  if (mode === 'edit' || mode === 'preview') return output()
  if (game.winner) return output(false, msg('The opening position is already over.'))

  let opponentDecisions = 0
  function reply() {
    while (!game.winner && game.actingSeat !== side) {
      check(++opponentDecisions + validCount <= 400, 'Invalid puzzle')
      if (game.publicQuestions) delete memory.legacyPriority
      const v = game.project(game.actingSeat)
      const at = puzzleMoment(v, memory)
      const next = memory.puzzle?.next ?? 0
      const picked = puzzleReply(v, plan, memory, () => game.project('omni'))
      const rule = replies?.length ? (picked ? next : undefined) : memory.puzzle?.used
      const key = picked?.key ?? choose(v, 'hard', memory, undefined, false)
      if (rule !== undefined || v.actions.length > 1) {
        const actionTaken = v.actions.find(a => a.key === key)
        const when = rule === undefined ? undefined : decisions?.[rule]?.when
        const step: OpponentStep = {
          after: validCount, at, rule, caption: picked?.move ? moveMessage(picked.move) : actionTaken ? decisionMessage(v, actionTaken) : msg('Architect'),
          state: before(v, actionTaken),
          ...(when && !matchesBoard(game.project('omni'), when) ? { mismatch: true } : {}),
        }
        const inspect = !action && !capture && stop === steps.length && validCount === moves.length
        const pause = capture && rule === undefined && (action ? validCount > moves.length :
          validCount === moves.length && steps.length >= Number(stop ?? 0))
        if (inspect || pause) {
          const options = puzzleOptions(v)
          const counts = new Map<string, number>()
          for (const {move} of options) {
            const id = stableJSON(move)
            counts.set(id, (counts.get(id) ?? 0) + 1)
          }
          offer = { step, board: game.project('omni'), selected: key,
            options: options.filter(o => counts.get(stableJSON(o.move)) === 1)
              .map(({action, move}) => ({key: action.key, move, caption: decisionMessage(v, action)})) }
          if (picked?.move) {
            const recorded = replyOption(picked.move)
            offer.selected = recorded.key
            offer.options.unshift(recorded)
          }
          if (game.needsTimingUpgrade()) offer.resumeTiming = currentSolutionVersion
          return
        }
        steps.push(step)
      }
      if (picked?.resumeTiming) game.resumeTiming(picked.resumeTiming)
      game.apply(v.side, key, picked?.plan)
    }
  }
  const lookup = (key: string) => game.playbackMode(side, key)
  function play(move: PuzzleMove, append = false, reviewPrograms?: string) {
    const label = 'Step ' + (validCount + 1)
    if (game.winner) throw Error(label + ' · The game is already over.')
    check(!append || line.length < 300, 'A solution can have up to 300 decisions.')
    const v = seat()
    const { action, plan } = puzzleChoice(v, replayPuzzleMove(game, move), label, lookup)
    if (append && game.resumeTiming()) move = { ...move, resumeTiming: currentSolutionVersion }
    game.apply(side, action.key, reviewPrograms ? { reviewPrograms } : plan)
    states.push(before(v, action))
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
    let move = choice.move
    if (plan.fundingPlan) {
      const split = puzzlePayment(v, key, plan.fundingPlan)
      if (!split) throw Error('Choose an amount from each available credit source.')
      move = split.move
    }
    if (plan.breakPlan) {
      const { ice, subs } = plan.breakPlan
      const selected = puzzleBreaks(v, subs).find(o => o.action.key === key && o.action.breakQuote?.ice === ice)
      check(selected, 'Invalid selection of subroutines')
      // Prefer an ordinary full-break choice when both actions coincide.
      const full = options.find(o => o.record.kind === 'break' && o.action.card === selected.action.card &&
        isDeepStrictEqual(withoutCopyIds(o.record), withoutCopyIds(selected.record)))
      move = full?.move ?? selected.move
      check(puzzleChoice(v, move, 'Break', lookup).action.card === selected.action.card,
        'Use individual breaker abilities or Fully break to record this encounter.')
    }
    play(move, true)
  }

  function record({ key, plan = {} }: NonNullable<AuthorInput['action']>) {
    if (game.winner) throw Error('The game is already over.')
    const initial = seat()
    const pause = puzzlePause(initial, key)
    if (pause) return play(pause, true)
    const first = initial.actions.find(a => a.key === key)
    if (!first) throw Error('Choose a current board action.')
    if (plan.gripBreak) {
      for (const step of gripBreakMoves(game, key, plan.gripBreak)) append(step.key, step.plan)
      return
    }
    if (plan.reviewPrograms) {
      const target = typeof plan.reviewPrograms === 'string' ? plan.reviewPrograms : undefined
      check(first.programInstall && (!target || first.programTargets?.includes(target)), 'Invalid install plan')
      const choice = puzzleOptions(initial, lookup).find(o => o.action.key === key)!
      if (!initial.reviewPrograms) play(puzzlePause(initial, 'review-programs')!, true)
      // Only the confirmed selection belongs in a portable solution.
      return play(choice.move, true, target)
    }
    if (side === 'runner' && plan.trashInstalled) {
      check(initial.programInstall, 'Invalid install plan')
      if (!plan.trashInstalled.length) {
        check(first.mode === 'decline', 'Invalid install plan')
        return append(key)
      }
      const options = puzzleOptions(initial, lookup)
      const choices = plan.trashInstalled.map(uid => {
        const move = options.find(o => o.action.card === uid)?.move
        check(move?.kind === 'select', 'Invalid install plan')
        return move
      })
      check(first.card === plan.trashInstalled[0] && initial.focus?.id, 'Invalid install plan')
      return play({ ...choices[0], purpose: 'trash', source: { id: initial.focus.id },
        targets: choices.flatMap(q => q.targets) }, true)
    }
    if (plan.trashInstalled && first.serverInstall) {
      // Re-create the manual replacement choices. The bundled interaction
      // itself has no equivalent in puzzleOptions.
      const { server, zone, required = [], minimum } = first.serverInstall
      const cards = initial.servers.find(s => s.id === server)?.[zone] ?? []
      const selected = plan.trashInstalled
      if (new Set(selected).size !== selected.length || selected.length < minimum ||
          required.some(uid => !selected.includes(uid)) ||
          selected.some(uid => !cards.some(c => c.uid === uid))) throw Error('Invalid replacement selection.')
      const source = first.card ?? initial.focus?.uid
      append(key)
      for (const uid of [...selected.filter(uid => !required.includes(uid)), undefined]) {
        const v = seat()
        if (game.winner || v.focus?.uid !== source) break
        const pick = v.actions.find(a => a.pickPurpose === 'replace' &&
          (uid ? a.card === uid : a.defaultDecline))
        if (!pick) break
        append(pick.key)
      }
      return
    }
    if (plan.pickKeys) {
      const pick = game.plannedPicks(side, plan.pickKeys)
      const before = opponentDecisions
      for (let step = 0; !game.winner && opponentDecisions === before; step++) {
        const index = pick(step)
        if (index < 0) break
        append(game.wireKey(index))
      }
      return
    }
    if (plan.orderKeys) {
      const ordered = plan.orderKeys.map(k => initial.actions.find(a => a.key === k))
      if (!initial.reaction?.order || ordered.length !== initial.actions.length ||
          new Set(ordered).size !== ordered.length || ordered.some(a => !a)) throw Error('Invalid selection.')
      append(key)
      // Choices after the first have new wire keys. Never queue through
      // an interrupt or guess among multiple matching choices.
      for (const wanted of ordered.slice(1)) {
        const next = seat()
        if (game.winner || !wanted || next.phase !== initial.phase || next.focus?.uid !== initial.focus?.uid) break
        const options = next.actions.filter(a => a.kind === wanted.kind &&
          a.card === wanted.card && a.id === wanted.id &&
          a.pickPurpose === wanted.pickPurpose && a.mode === wanted.mode)
        if (options.length !== 1) break
        append(options[0].key)
      }
      return
    }
    if (plan.discards) {
      if (first.kind === 'end-turn') append(key)
      for (const uid of plan.discards) {
        const pick = seat().actions.find(a => a.card === uid && a.pickPurpose === 'discard')
        if (!pick) break
        append(pick.key)
      }
      return
    }
    append(key, plan)
    const { runServer, iceHost, rigHost } = plan
    if (!runServer && !iceHost && !rigHost) return
    const next = seat()
    if (game.winner || next.run || !first.card || next.focus?.uid !== first.card) return
    const options = next.actions.filter(a => runServer
      ? next.runSource?.uid === first.card && a.pickPurpose === 'run' && a.mode === runServer
      : a.pickPurpose === (rigHost ? 'host' : 'hostOnIce') && a.card === (rigHost ?? iceHost))
    if (options.length === 1) append(options[0].key)
  }

  try {
    reply()
    for (const move of moves) play(move)
    if (action) record(action)
    if (game.winner === side) {
      // Verify with the same bounded playback used to publish an edition.
      // Keep no demonstration in the shared cache.
      lines[index] = { ...selected, moves: line }
      checkAuthoredSolution(withLines(puzzle, lines), puzzle.id, index)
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
    return output(false, msg(e instanceof Invalid ? e.message : 'That action is unavailable'))
  }
}

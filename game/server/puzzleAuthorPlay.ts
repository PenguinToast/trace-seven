import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { msg, type Message } from '../engine/messages.ts'
import { moveMessage, playedMove } from '../engine/playbackMove.ts'
import { parseStop } from '../engine/timing.ts'
import { boardMoveKey, type BoardPlan } from '../protocol.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { currentSolutionVersion, type PuzzleMove } from '../puzzles/types.ts'
import type { AuthorInput, AuthorResult } from '../puzzles/author.ts'
import { gripBreakMoves } from './gripBreak.ts'
import { privateBoard, withoutPreparation } from './model.ts'
import { puzzleBreaks, puzzleChoice, puzzleOptions, puzzlePause, replayPuzzleMove, withoutCopyIds } from './puzzleMoves.ts'
import { checkAuthoredSolution, validateDraft } from './puzzleValidation.ts'
import type { MovePlan } from '../types.ts'
import { parseMove } from './boardMove.ts'
import { Invalid, check, isRecord } from './validation.ts'

// A fresh Match per request. Undo only needs the shorter list of portable moves.
// Only solver decisions and explicit pauses can enter the recording.
export function puzzleAuthorPlay(input: unknown): AuthorResult {
  check(isRecord(input) && isRecord(input.puzzle))
  const { mode } = input
  check(mode === 'edit' || mode === 'preview' || mode === 'record')
  const puzzle = validateDraft({ ...input.puzzle, moves: input.moves ?? input.puzzle.moves ?? [] })
  const { moves } = puzzle
  if (!moves.length) puzzle.solutionVersion = currentSolutionVersion
  let action: AuthorInput['action']
  if (input.action !== undefined) {
    check(mode === 'record' && isRecord(input.action))
    const { key, plan = {} } = input.action
    check(typeof key === 'string' && isRecord(plan))
    check(/^\d+\.\d+$/.test(key) ||
      (!Object.keys(plan).length && (key === 'review-programs' || key === 'hold' || key === 'windows' || parseStop(key, puzzle.side))))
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
  const output = (verified = false, error?: Message): AuthorResult => ({
    view: mode === 'edit' ? game.project('omni') : seat(),
    solutionVersion: puzzle.solutionVersion, moves: line, validCount, verified, ...(error ? { error } : {}),
  })
  if (mode === 'edit' || mode === 'preview') return output()
  if (game.winner) return output(false, msg('The opening position is already over.'))

  let opponentDecisions = 0
  function reply() {
    while (!game.winner && game.actingSeat !== side) {
      check(++opponentDecisions + validCount <= 400, 'Invalid puzzle')
      if (game.publicQuestions) delete memory.legacyPriority
      const v = game.project(game.actingSeat)
      game.apply(v.side, choose(v, 'hard', memory, undefined, false))
    }
  }
  const lookup = (key: string) => game.playbackMode(side, key)
  function play(move: PuzzleMove, append = false, reviewPrograms?: string) {
    const label = 'Step ' + (validCount + 1)
    if (game.winner) throw Error(label + ' · The game is already over.')
    check(!append || line.length < 300, 'A solution can have up to 300 decisions.')
    const { action, plan } = puzzleChoice(seat(), replayPuzzleMove(game, move), label, lookup)
    if (append && game.resumeTiming()) move = { ...move, resumeTiming: currentSolutionVersion }
    game.apply(side, action.key, reviewPrograms ? { reviewPrograms } : plan)
    validCount++
    if (append) line.push(move)
    reply()
  }

  // Match a wire key to the same portable choice the checker will replay.
  // It adds slot IDs for identical copies only when required.
  function append(key: string, plan: MovePlan = {}) {
    const v = seat()
    const options = puzzleOptions(v, lookup)
    const choice = options.find(o => o.action.key === key)
    if (!choice) throw Error('Choose a current board action.')
    let move = choice.move
    if (plan.fundingPlan) {
      const accounts = v.funding?.sources.filter(s => s.assigned === undefined)
      if (move.kind !== 'pay' || !accounts || accounts.length !== plan.fundingPlan.length ||
          plan.fundingPlan[0]?.amount !== move.credits ||
          plan.fundingPlan.some((s, i) => s.source !== (accounts[i].uid ?? accounts[i].kind) ||
            !Number.isSafeInteger(s.amount) || s.amount < 0))
        throw Error('Choose an amount from each available credit source.')
      if (plan.fundingPlan.length > 1) move = withoutCopyIds(playedMove(v, key, plan))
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
      checkAuthoredSolution({ ...puzzle, moves: line }, puzzle.id)
      return output(true)
    }
    if (game.winner) return output(false, msg('Goal missed'))
    return output()
  } catch (e) {
    if (validCount < line.length)
      return output(false, msg('Step {0} · {1} is no longer available.', validCount + 1, moveMessage(line[validCount])))
    return output(false, msg(e instanceof Invalid ? e.message : 'That action is unavailable'))
  }
}

import { isDeepStrictEqual } from 'node:util'
import { deflateSync, inflateSync } from 'node:zlib'
import { Match as Game } from '../engine.ts'
import type { ReplayInput } from '../engine/replay.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { version } from '../version.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; key: string; frame: Uint8Array }
export type Move = { key: string; input: ReplayInput }
type Recording = { frame: Frame; menu?: string[] }

// Keep engine metadata outside the views. The small move, stored
// in steps.key, lets a restart under the same rules skip inflating older frames.
export function encode(frame: Frame, menu: string[]) {
  return deflateSync(JSON.stringify({ frame, menu }), { level: 6 })
}
export function decode(s: Step): Recording {
  const value = JSON.parse(inflateSync(s.frame).toString())
  return 'frame' in value ? value : { frame: value }
}
export function moveFrom(key: string): { key: string; input?: ReplayInput } {
  check(typeof key === 'string', 'Missing saved decision')
  if (!key.startsWith('{')) return { key }
  const move = JSON.parse(key)
  check(typeof move.key === 'string' && move.input, 'Invalid saved decision')
  return move
}

export function deal(m: Match) {
  const puzzle = m.puzzle ? findPuzzle(m.puzzle) : undefined
  check(!m.puzzle || puzzle, 'This puzzle is no longer available.')
  const scenario = m.heist ? { setup: m.setup!, heist: m.heist } : scenarioFor(m)
  return new Game(m.seed, m.seats.corp.deck!, m.seats.runner.deck!, scenario, puzzle, !!m.room && m.spectators)
}

// Keep the hidden hands, deck order, run position, card state, mission,
// decision owner and timing. A different menu order, wording or log entry
// doesn't change these. Normalize optional fields as in the stored JSON.
// The facedown badge describes visibility already captured in the seat
// views. Older recordings lack it, including those with positional menus.
// Resource changes describe how the balances changed; verify the balances themselves.
// Install timing and run-event history are derived from replaying the inputs.
// A change to takeback eligibility can't change a recorded position.
const feedback = ['winCondition', 'choices', 'reversible', 'identityAbility', 'pause', 'accessing', 'priorAccess', 'preventedStop', 'reaction', 'trigger', 'triggerText', 'triggerIncome', 'effectChoices', 'pickHint', 'pickSteps', 'pickVerb', 'pickGain', 'pickGroup', 'subEffect', 'events', 'resources', 'advancements', 'cascades', 'facedown', 'hostedState', 'installedThisTurn', 'playedRunEvent', 'traversal', 'runSource', 'otherZone', 'traceBid', 'funding', 'incomingDamage', 'psiBid', 'playWarning']
const display = new Set([...feedback, 'actions', 'prompt', 'log', 'logCount', 'label', 'title', 'reason'])
const hints = new Set([
  ...feedback, 'singleClick', 'iceInstall', 'serverInstall', 'fixedServer', 'runTargets', 'iceHosts', 'rigHosts', 'breakQuote', 'subIndex', 'emptyPurge',
  'discardCount', 'pickPurpose', 'pickByTitle', 'deckPosition', 'mode', 'access', 'accessSource', 'accessUid', 'answer', 'creditCost', 'poolAfter', 'breakCount', 'abilityMode',
])
function positionalFrame(frame: Frame) {
  return JSON.stringify(frame, function (key, value) {
    // Basic runs and modal costs gained quotes. Keep checking other click costs.
    if (key === 'clickCost' && (this.kind === 'run' || this.kind === 'choice' ||
        (this.kind === 'ability' && this.runTargets))) return undefined
    return hints.has(key) ? undefined : value
  })
}
function board(frame: Frame) {
  return JSON.parse(JSON.stringify(frame, (key, value) => display.has(key) ? undefined : value))
}

export class IncompatibleHeist extends Invalid {
  constructor() {
    super('This heist used earlier rules and cannot resume. To end it, open Match or Menu and choose Concede.')
  }
}

export async function restoreGame(
  m: Match,
  path: Omit<Step, 'frame'>[],
  load: (revisions: number[]) => Promise<Map<number, Step>>,
  checkpoint?: Game,
) {
  const older = m.version !== version
  const failure = older
    ? 'This match used earlier rules and cannot resume. Start a new match or rewind to an earlier decision.'
    : 'Could not reproduce this save. The recorded match was preserved.'
  const mismatch = () => older && m.heist ? new IncompatibleHeist() : new Invalid(failure)
  check((checkpoint !== undefined || path[0]?.rev === 0) && path.at(-1)?.rev === m.head, failure)
  // The first board is the opening deal or the verified in-memory
  // checkpoint. Its input has already been applied.
  const moves = path.slice(1).map((d) => moveFrom(d.key))

  // Verify every active ancestor when rules change. For positional saves,
  // even one unchecked menu could silently turn the next key into another play.
  const verifyAll = older || moves.some((move) => !move.input)
  let game: Game
  try {
    game = checkpoint ?? deal(m)
  } catch {
    throw mismatch()
  }
  for (let i = 0; i < path.length; i += 128) {
    const batch = path.slice(i, i + 128)
    const required = verifyAll ? batch : batch.filter((d) => d.rev === m.head)
    const tape = await load(required.map((d) => d.rev))
    for (const [offset, d] of batch.entries()) {
      const pos = i + offset
      if (pos) {
        const { key, input } = moves[pos - 1]
        try {
          if (input) game.resume(d.side, input)
          else game.apply(d.side, key)
        } catch {
          throw mismatch()
        }
      }
      const last = d.rev === m.head
      if (!verifyAll && !last) continue
      const step = tape.get(d.rev)
      check(step, failure)
      const recorded = decode(step)
      const actual = game.frame()
      // Rewind can reach an older frame after a match has upgraded. Compare
      // every selection and limit present before order and hosting summaries.
      for (const seat of ['corp', 'runner', 'omni'] as const) {
        const view = actual[seat], saved = recorded.frame[seat]?.pickProgress
        if (!view?.pickProgress) continue
        if (!saved) delete view.pickProgress
        else if (!saved.orderedPrints && view.pickProgress.orderedPrints)
          view.pickProgress = { picked: view.pickProgress.picked, limit: view.pickProgress.limit }
      }
      // Either seat can revoke spectating. Earlier recordings can still
      // contain public views, but all seat and omniscient checks remain.
      if (!m.spectators) delete recorded.frame.spectator
      const positional = last ? !recorded.menu : !moves[pos].input
      if (positional) {
        if (positionalFrame(actual) !== positionalFrame(recorded.frame)) throw mismatch()
      } else if (!isDeepStrictEqual(board(actual), board(recorded.frame))) {
        throw mismatch()
      }
      if (last && recorded.menu) {
        // The saved board may still be open in another tab. Interpret all
        // outstanding wire keys in their original order until the next input.
        const seat = actual.corp.decision
        const pending = recorded.frame[seat].actions
        if (pending.length !== recorded.menu.length ||
            pending.some((a, j) => a.key !== actual[seat].actions[j]?.key)) throw mismatch()
        try {
          game.restoreMenu(recorded.menu)
        } catch {
          throw mismatch()
        }
      }
    }
  }
  return game
}

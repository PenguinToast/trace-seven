import { isDeepStrictEqual } from 'node:util'
import { choose } from '../ai.ts'
import { policyRoll } from '../policyRoll.ts'
import { rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { checkRevision } from './limits.ts'
import { check, identifier } from './validation.ts'
import { opponentSteps } from './opponentSteps.ts'
import type { MatchStore } from './matchStore.ts'
import { lessonStep, seat, seatView, type Head, type Match } from './model.ts'
import { puzzleReply } from '../puzzles/moves.ts'
import { practiceOpponentList, skirmishBot } from './solo.ts'

export type BotTurn = { match: Match; head: Head; side: Side }

// The timer holds the same snapshot that offered this decision. Neither
// scripted replies nor the AI may advance the saved memory speculatively.
function plan({ match, head, side }: BotTurn, metrics?: BotContext['metrics']) {
  try {
    checkRevision(match.revision)
    if (head.decisionNumber === undefined) throw Error('No live decision for the opponent')
    const memory = structuredClone(match.memory)
    const view = { ...seatView(head.frame, side), decklist: match.seats[side].deck?.cards }
    const lesson = lessonStep(match, view)
    if (lesson) return { key: lesson.key, memory }
    const scripted = puzzleReply(view, match.puzzlePlan, memory, () => head.frame.omni)
    if (scripted) return { key: scripted.key, plan: scripted.plan, memory }
    const started = performance.now()
    try {
      const practice = skirmishBot(match, side)
      const roll = practice ? policyRoll(match.seed, view, head.decisionNumber) : undefined
      const key = choose(view, match.level!, memory, practiceOpponentList(match, side), practice, roll)
      return { key, memory }
    } finally {
      metrics?.thought(match, side, performance.now() - started)
    }
  } catch (error) {
    // An error from a superseded offer must not pause its replacement.
    return { error }
  }
}

type BotContext = {
  store: MatchStore
  online: (owner: string) => boolean
  changed: (match: Match) => Promise<unknown>
  metrics?: Pick<GameplayTelemetry, 'thought'>
}

async function applyChoice(store: MatchStore, match: Match, side: Side, choice: ReturnType<typeof plan>) {
  if ('error' in choice) throw choice.error
  match.memory = choice.memory
  await store.move(match, side, choice.key, choice.plan)
}

// Like a timer, Next plans from a public checkpoint without holding a
// transaction. A stale request might still have a receipt, so defer its
// rejection until the write path has checked for a previous commit.
export async function planOpponentStep({ store, metrics }: BotContext, owner: string, id: unknown, revision: unknown,
  authorized: () => Promise<boolean>) {
  if (!identifier(id)) return
  const turn = await store.read(async () => {
    if (!await authorized()) return
    const match = await store.get('matches', id, undefined, owner)
    const human = seat(match, owner)
    if (!human || revision !== match.revision || opponentSteps(match, human) !== 'paused') return
    const side = rival(human), head = await store.head(match)
    if (head.frame[side].decision === side) return { match, side, head }
  })
  if (turn) return { match: turn.match, choice: plan(turn, metrics) }
}

export type OpponentStep = Awaited<ReturnType<typeof planOpponentStep>>

// Consume the pause and apply exactly one move under the row lock. No
// intermediate frame or release token can accidentally resume a later pause.
export async function stepBotTurn(store: MatchStore, match: Match, human: Side, revision: unknown, step: OpponentStep) {
  check(step && revision === match.revision && opponentSteps(match, human) === 'paused' &&
    isDeepStrictEqual(step.match, match), 'The board changed. Select the action again.', 'stale_board')
  delete match.opponentMove
  await applyChoice(store, match, rival(human), step.choice)
}

export async function playBotTurn({ store, online, changed, metrics }: BotContext, turn: BotTurn) {
  const { match, side } = turn
  const human = rival(side)
  if (!online(match.seats[human].owner) || opponentSteps(match, human) === 'paused') return
  const choice = plan(turn, metrics)
  return store.write(async () => {
    const current = await store.get('matches', match.id)
    if (current.room || current.winner || current.seats[side].owner !== 'AI' || !online(current.seats[human].owner)) return
    const head = await store.head(current)
    // Compare the whole saved snapshot, including branch, recording epoch,
    // and changes such as lesson settings that don't advance the revision.
    if (!isDeepStrictEqual(current, match)) return { retry: { match: current, head } }
    if (head.frame[side].decision !== side || opponentSteps(current, human) === 'paused') return
    await applyChoice(store, current, side, choice)
    await changed(current)
    return { moved: current }
  })
}

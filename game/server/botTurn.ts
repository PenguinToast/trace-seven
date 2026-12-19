import { isDeepStrictEqual } from 'node:util'
import { choose } from '../ai.ts'
import { policyRoll } from '../policyRoll.ts'
import { rival } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { checkRevision } from './limits.ts'
import type { MatchStore } from './matchStore.ts'
import { lessonStep, seatView, type Head, type Match } from './model.ts'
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
      const tier = match.adaptive?.tier ?? match.level!
      const practice = skirmishBot(match, side)
      const roll = practice ? policyRoll(match.seed, view, head.decisionNumber) : undefined
      const key = choose(view, tier, memory, practiceOpponentList(match, side), practice, roll)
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

export async function playBotTurn({ store, online, changed, metrics }: BotContext, turn: BotTurn) {
  const { match, side } = turn
  const human = rival(side)
  if (!online(match.seats[human].owner)) return
  const choice = plan(turn, metrics)
  return store.write(async () => {
    const current = await store.get('matches', match.id)
    if (current.room || current.winner || current.seats[side].owner !== 'AI' || !online(current.seats[human].owner)) return
    const head = await store.head(current)
    // Compare the whole saved snapshot, including branch, recording epoch,
    // and changes such as lesson settings that don't advance the revision.
    if (!isDeepStrictEqual(current, match)) return { retry: { match: current, head } }
    if (head.frame[side].decision !== side) return
    if ('error' in choice) throw choice.error
    current.memory = choice.memory
    await store.move(current, side, choice.key, choice.plan)
    await changed(current)
    return { moved: current }
  })
}

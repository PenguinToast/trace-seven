// Hints use the player's board view. Hard Skirmish bots can additionally
// consult the registered opponent list without changing that view.
import type { Message } from './engine/messageFormat.ts'
import type { OpponentList } from './ai/opponent.ts'
import type { Action, View } from './types.ts'
import { context } from './ai/context.ts'
import { observeDecision, rememberAction, type Difficulty, type Memory } from './ai/memory.ts'
import { corpStyle } from './ai/decks.ts'
import { rank } from './ai/policy.ts'
import { avoidOptionalLoop } from './ai/optionalVisits.ts'

export type { Context } from './ai/context.ts'
export type { Difficulty, Memory } from './ai/memory.ts'
export { price } from './ai/encounters.ts'

/** A hint has no access to the bot's memory and cannot modify it. */
export function recommend(view: View): { action: Action; reason: string; reasonMessage?: Message } | undefined {
  const memory = view.side === 'corp' ? { corpStyle: corpStyle(view) } : {}
  return rank(context(view, 'hard', memory))
}

/** The caller persists this seat's memory with the match and restores it on rewind. */
export function choose(view: View, difficulty: Difficulty | number, memory: Memory, opponentList?: OpponentList, skirmish = true, roll?: number): string {
  return decide(view, difficulty, memory, opponentList, skirmish, roll).action.key
}

/** Offline reviewers can inspect the selected plan without ranking twice. */
export function decide(view: View, difficulty: Difficulty | number, memory: Memory, opponentList?: OpponentList, skirmish = true, roll?: number) {
  const x = observeDecision(view, difficulty, memory, opponentList, skirmish)
  const preferred = rank(x, undefined, roll)
  if (!preferred) throw Error('No legal decision for this seat')
  const selected = avoidOptionalLoop(x, preferred, memory)
  rememberAction(x, selected.action, memory)
  return selected
}

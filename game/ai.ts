// Browser hints use only the current player's view. Each request is
// independent of the native opponent's private memory and registration.
import type { Message } from './engine/messageFormat.ts'
import type { Action, View } from './types.ts'
import { context } from './ai/context.ts'
import { corpStyle } from './ai/decks.ts'
import { rank } from './ai/policy.ts'

export type { Memory } from './ai/memory.ts'

export function recommend(view: View): { action: Action; reason: string; reasonMessage?: Message } | undefined {
  const memory = view.side === 'corp' ? { corpStyle: corpStyle(view) } : {}
  return rank(context(view, 'hard', memory))
}

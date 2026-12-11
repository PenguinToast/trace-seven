import type { Message } from '../engine/messages.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { BoardPlan } from '../protocol.ts'
import type { Side, View } from '../types.ts'
import type { PuzzleListing } from './listing.ts'
import type { PublishedPuzzle, Puzzle } from './types.ts'

export type AuthorInput = {
  puzzle: Puzzle
  mode: 'edit' | 'preview' | 'record'
  moves?: PlaybackMove[]
  action?: { key: string; plan?: BoardPlan }
}
export type AuthorResult = {
  view: View
  solutionVersion?: Puzzle['solutionVersion']
  moves: PlaybackMove[]
  validCount: number
  verified: boolean
  error?: Message
}

export type DraftSummary = {
  id: string
  revision: number
  updated: number
  title: string
  side: Side
  art: string
  publication?: { id: string; key?: string; visibility: 'public' | 'link'; current: boolean }
}

export type PuzzleDraft = DraftSummary & { puzzle: PublishedPuzzle }
export const communityPageSize = 54
export type CommunityPuzzle = PuzzleListing & { author: string }

export function isCommunityPuzzle(id: string) {
  return /^user-[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id)
}

export const puzzleAuthorLimits = { total: 200, installed: 50 } as const
export function authorCardCounts(p: Puzzle) {
  let installed = p.rig?.length ?? 0
  for (const site of p.servers ?? []) installed += (site.ice?.length ?? 0) + (site.root?.length ?? 0)
  let total = installed + 2 // Include both identities.
  for (const seat of [p.corp, p.runner]) {
    for (const pile of [seat.hand, seat.deck, seat.discard, seat.scored]) total += pile?.length ?? 0
  }
  return { installed, total }
}

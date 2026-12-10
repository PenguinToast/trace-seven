import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { Side, View } from '../types.ts'

export const puzzleStartTurn = 5

// The intervening opponent turn belongs to the solver turn just completed.
// Game.turn advances with the Corp, even when the solver is the Runner.
export function puzzleTurn(view: Pick<View, 'turn' | 'active'>, side: Side) {
  return view.turn - puzzleStartTurn + (side === 'runner' && view.active === 'corp' ? 0 : 1)
}

export type Slot = string | { id: string; counters?: Record<string, number>; rezzed?: boolean }
type Seat = {
  identity: string
  credits: number
  hand?: string[]
  deck?: string[]
  discard?: string[]
  scored?: string[]
  tags?: number
}

export const puzzleZones = [
  'hq', 'rd', 'archives', 'grip', 'stack', 'heap', 'rig', 'corpScored', 'runnerScored', 'ice', 'root',
] as const
export type PuzzleZone = typeof puzzleZones[number]
export const puzzleCounters = ['advancement', 'agenda', 'credit', 'power', 'virus', 'badPub'] as const
export type PuzzleCounter = typeof puzzleCounters[number]
export type PuzzleResource = 'credits' | 'tags' | 'clicks' | 'mark'
export type PuzzleIntel = string | { side: Side; resource: PuzzleResource } | {
  zone: PuzzleZone
  server?: string
  // One-based, in setup order. Omit count for the rest of the zone.
  start?: number
  count?: number
  show?: 'cards' | 'contents' | 'types' | 'count'
  // Names a single installed card and discloses only this counter.
  counter?: PuzzleCounter
}

export type Puzzle = {
  id: string
  title: string
  side: Side
  difficulty: 1 | 2 | 3 | 4
  art: string
  intel?: PuzzleIntel[]
  hints: [string, string]
  insight: string
  target:
    | { kind: 'score' | 'steal'; count?: number; card?: string; server?: string }
    | { kind: 'trash'; count?: number; card?: string }
    | { kind: 'points' | 'flatline' }
  clicks: number
  // Solver turns, including the partially played opening turn. Defaults to one.
  turns?: number
  corp: Seat
  runner: Seat
  rig?: Slot[]
  servers?: { id: string; ice?: Slot[]; root?: Slot[] }[]
  flags?: Record<string, number>
}

// A reply is offered once, in the opponent's action phase after this
// solver turn. Architect handles all other decisions.
export type PuzzleReply = { turn: number; clicks: number; move: PlaybackMove }
// Any matching clause gives a legal plan priority. All fields in a
// clause must match public information at the first reply window.
export type PuzzleCondition = {
  rigMissing?: string
  facedownArchives?: number
  server?: string
  ice?: number
  advancement?: number
}
export type PuzzleScript = { replies: PuzzleReply[]; preferWhen?: PuzzleCondition[] }
export type PuzzlePlans = { tieBreak: number; scripts: PuzzleScript[] }
export type PuzzleLine = { moves: PlaybackMove[] } & Partial<PuzzleScript>
export type PublishedPuzzle = Puzzle & PuzzleLine & { alternatives?: PuzzleLine[] }

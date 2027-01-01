import { cardCounterKinds } from '../cardCounters.ts'
import { hosting } from '../registry.ts'
import type { CardPosition } from './locations.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { AbilityUse } from '../engine/abilityIdentity.ts'
import { serverZones } from '../engine/state.ts'
import type { InitialTiming } from '../engine/timing.ts'
import type { ArchivesOffer, Side, View } from '../types.ts'

export function isCommunityPuzzle(id: string) {
  return /^user-[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id)
}

export const puzzleStartTurn = 5
export const puzzleServerLimit = 24
export const puzzleIntelLimit = 24
export const puzzleInstallLimit = hosting.limits.tablePile
export const puzzlePileLimit = 100
export const puzzleHostDepth = hosting.limits.hostDepth

// Keep the editor's picker and the scenario validator on the same rules.
export const rigTypes = ['program', 'hardware', 'resource']
const remoteRoot = ['upgrade', 'asset', 'agenda']
const centralRoot = ['upgrade']
export const rootTypes = (site: string) => site.startsWith('remote') ? remoteRoot : centralRoot

// The intervening opponent turn belongs to the solver turn just completed.
// Turn zero is the opponent's opening, before the first solver turn.
// Game.turn advances with the Corp, even when the solver is the Runner.
export function puzzleTurn(view: Pick<View, 'turn' | 'active'>, side: Side) {
  return view.turn - puzzleStartTurn + (side === 'runner' && view.active === 'corp' ? 0 : 1)
}

type OrientedCopy = { id: string; faceup?: boolean }
export type Slot = string | OrientedCopy & {
  marks?: Record<string, number>
  installed?: number
  counters?: Record<string, number>
  rezzed?: boolean
  hosted?: Slot[]
}
export const idOf = (slot: Slot) => typeof slot === 'string' ? slot : slot.id
// Where either orientation is legal, a bare ID means faceup.
export const startsFaceup = (slot: Slot) => typeof slot === 'string' || slot.faceup !== false
export const hostedCards = (slot: Slot) => typeof slot === 'string' ? [] : slot.hosted ?? []
export const removedCopy = (id: string) => ({ id, marks: { removed: 1 as const } })
type Seat<Discard = string> = {
  identity: Slot
  credits: number
  hand?: string[]
  deck?: string[]
  discard?: Discard[]
  scored?: Slot[]
  // The match also uses "other" for temporary cards. Only removed
  // copies belong here at an authored opening.
  other?: ReturnType<typeof removedCopy>[]
  tags?: number
}

export const puzzleZones = [
  'hq', 'rd', 'archives', 'grip', 'stack', 'heap', 'rig', 'corpScored', 'runnerScored',
  'corpRemoved', 'runnerRemoved', ...serverZones,
] as const
export type PuzzleZone = typeof puzzleZones[number]
export const puzzleCounters = cardCounterKinds
export type PuzzleCounter = typeof puzzleCounters[number]
export type PuzzleResource = 'credits' | 'tags' | 'clicks' | 'mark'
export type PuzzleHost = Partial<CardPosition>
export type PuzzleSelection<Host extends PuzzleHost = PuzzleHost> = {
  zone: PuzzleZone
  server?: string
  // Follow each host from the board inward. Intel selects a specific
  // slot at every level. Live rules can follow multiple matching hosts.
  hosts?: Host[]
  // One-based slots. count limits the range before any card filter.
  start?: number
  count?: number
  counter?: PuzzleCounter
}
type ResourceSelection = { side: Side; resource: Exclude<PuzzleResource, 'mark'> }
export type PuzzleIntel = string | ResourceSelection | { side: 'runner'; resource: 'mark' }
  | (PuzzleSelection<CardPosition> & { show?: 'cards' | 'contents' | 'types' | 'count' })

export type Puzzle = {
  solutionVersion?: number
  solutionPool?: number
  id: string
  title: string
  side: Side
  // Active seat at the opening action window. Defaults to the solver.
  active?: Side
  timing?: InitialTiming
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
  // Solver turns only. Defaults to one.
  turns?: number
  corp: Seat<string | OrientedCopy>
  runner: Seat
  rig?: Slot[]
  servers?: { id: string; ice?: Slot[]; root?: Slot[] }[]
  flags?: Record<string, number>
  abilitiesUsed?: AbilityUse[]
}

export const openingSide = (p: Pick<Puzzle, 'side' | 'active'>) => p.active ?? p.side
// Match.serial advances once per active turn. Card use and install stamps
// have the same values in an authored position and a saved match.
export const openingSerial = (p: Pick<Puzzle, 'side' | 'active'>) =>
  2 * puzzleStartTurn - Number(p.side === 'corp') - Number(openingSide(p) !== p.side)
export const openingClicks = (p: Puzzle, side: Side) => side === openingSide(p) ? p.clicks : 0

// A reply is offered once, in the opponent's action phase after this
// solver turn. Architect handles all other decisions.
export type PuzzleReply = { turn: number; clicks: number; move: PuzzleMove }
// Compare a resource, number of matching cards, or total of their counters.
type Measure = ResourceSelection | (PuzzleSelection & { card?: string })
export type PuzzleCondition =
  | (Measure & ({ equals: number } | { atLeast: number } | { atMost: number }))
  | { all: PuzzleCondition[] }
  | { any: PuzzleCondition[] }
// Decisions follow the opponent's actual offers. Solver pauses and unrelated
// actions don't change the address of an approach to a particular ice.
export type PuzzleMoment = {
  turn: number
  active: Side
  phase: string
  window?: View['window']
  server?: string
  ice?: string
  position?: number
  copy?: string
  rezzed?: true
  focus?: string
  question?: string
  clicks?: number
  occurrence: number
  offer?: number
}
export type PuzzleDecision = {
  at: PuzzleMoment
  move?: PuzzleMove // Omit to explicitly delegate this branch to Architect.
  when?: PuzzleCondition
  repeat?: true
}
export type PuzzleScript = {
  replies: PuzzleReply[]
  preferWhen?: PuzzleCondition
  decisions?: PuzzleDecision[]
  // Demonstrates an opponent reply without requiring a solver win.
  defense?: true
}
export type PuzzlePlans = { tieBreak: number; scripts: PuzzleScript[]; recording?: true }
export type PuzzleAction = PlaybackMove & { variant?: string }
export type PuzzleCopy = { slot: string; id: string }
export type PuzzleArchivesPick = {
  target: PuzzleCopy
  steal?: true
  source?: PuzzleCopy
  safe: boolean
  tools: (Omit<ArchivesOffer['tools'][number], 'uid'> & { slot: string })[]
}
// Opponent shortcuts expand into ordinary moves only while the expected
// follow-up is available. An unrezzed host has a slot but no visible print.
export type PuzzleBundle =
  | { runServer: string }
  | { rigHost: PuzzleCopy }
  | { iceHost: { slot: string; id?: string } }
  | { gripBreak: { ice?: PuzzleCopy; subs: number[]; cards: PuzzleCopy[] } }
  | { archives: PuzzleArchivesPick[] }
  | { orderKeys: PuzzleAction[] }
  | { pickKeys: PuzzleAction[] }
  | { trashInstalled: PuzzleCopy[] }
  | { reviewPrograms: true | PuzzleCopy }
  | { discards: PuzzleCopy[] }
  | { breakPlan: { ice: PuzzleCopy; subs: number[] } }
export type PuzzleMove = PuzzleAction & { bundle?: PuzzleBundle; resumeTiming?: number }
export function puzzleCommand(step: PuzzleMove): PuzzleMove {
  if (!step?.resumeTiming) return step
  const { resumeTiming, ...move } = step
  return move
}
export type PuzzleLine = { moves: PuzzleMove[] } & Partial<PuzzleScript>
export type PublishedPuzzle = Puzzle & PuzzleLine & { alternatives?: PuzzleLine[] }

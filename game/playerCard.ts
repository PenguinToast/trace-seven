import type { ProfileArt } from './appearance.ts'
import type { WinCondition } from './outcomes.ts'
import type { Brief } from './protocol.ts'
import type { PuzzleStats } from './puzzles/social.ts'
import type { Puzzle } from './puzzles/types.ts'
import type { Side } from './types.ts'

export const playerSections = ['multi', 'skirmish', 'solo', 'created', 'identities', 'totals', 'recent'] as const
export type PlayerPrivacy = Record<typeof playerSections[number], boolean> & { audience: 'private' | 'link' | 'public' }
export const privateProfile: PlayerPrivacy = {
  audience: 'private', multi: false, skirmish: false, solo: false, created: false, identities: false, totals: false, recent: false,
}

export const personalCounts = ['agendas', 'spent', 'nonPool', 'draws', 'installs', 'plays', 'basicCredit', 'basicDraw'] as const
export type PlayerMetric = typeof personalCounts[number] | 'runs' | 'successfulRuns' | 'broken' | 'fired'
export type PlayTotals = {
  /** Games contributing at least one counter. Coverage can differ by metric. */
  games: number
  values: Partial<Record<PlayerMetric, number>>
  coverage: Partial<Record<PlayerMetric, number>>
}
export type PlayerResult = { side: Side; won: boolean; finish?: WinCondition }
export type RecentGame = { brief: Brief; vs: { games: number; wins: number; draws?: number } }
export type PlayerRecord = {
  games: number
  wins: number
  draws?: number
  finishes: Partial<Record<WinCondition | 'other', number>>
  totals?: PlayTotals
  /** Only present on the owner's card. */
  gamesRecent?: RecentGame[]
}
export type ModeRecord = {
  both: PlayerRecord
  runner: PlayerRecord
  corp: PlayerRecord
  identities?: (PlayerRecord & { id: string; side: Side })[]
  /** At most three visitor summaries for this mode, regardless of filter. */
  recent?: PlayerResult[]
}
export type SoloMilestones = {
  lessons: number
  course: number
  solved: number
  official: number
  daily?: number
  chapter?: number
  security: number
  runners: number
  roster: number
}
export type Creation = Pick<Puzzle, 'id' | 'title' | 'art' | 'side' | 'difficulty'> & { stats: PuzzleStats }
export type PlayerCard = {
  name: string
  art: ProfileArt
  multi?: ModeRecord
  skirmish?: ModeRecord
  solo?: SoloMilestones
  created?: Creation[]
}
export type OwnPlayerCard = PlayerCard & { privacy: PlayerPrivacy; revision: number; key?: string }

import type { Intent, BoundaryIntent } from './intent.ts'
import type { Observations } from './opponent.ts'
import type { CorpStyle } from './decks.ts'
import type { RunBudget } from './runner/retries.ts'
import type { RevealedCards } from './revealed.ts'

// Local hint inputs and archived observation encoders. The native opponent
// owns all persisted decision state.
export type Difficulty = 'easy' | 'medium' | 'hard'
export interface Memory {
  /** Observed opening additions, independent of where these copies move. */
  startingCards?: string[]
  seen?: Record<string, number>
  /** Last Corp balance observed during the Runner's turn. */
  corpBalance?: number
  /** Largest observed balance entering a turn this hidden root survived. */
  pastBalance?: Record<string, number>
  shown?: Observations
  // For ablations in offline self-play only.
  beliefWeight?: number
  turn?: number
  collectedDraw?: boolean
  runs?: Record<string, number>
  basicRun?: boolean
  stoppedRuns?: RunBudget[]
  sakaiAccess?: string
  success?: boolean
  checked?: string[]
  agendas?: string[]
  // Only installed roots the Runner actually accessed retain their handles.
  knownRoots?: Record<string, string>
  revealed?: RevealedCards
  // True only while every R&D card accessed this turn left the deck.
  freshRD?: boolean
  reached?: Record<string, boolean>
  runCard?: string
  marks?: Record<string, string>
  bankhar?: string
  /** Reevaluate this turn's objective after leaving and entering runs. */
  runGoal?: { goals: string[]; resources: string[]; guide?: string[]; byVisit: number }
  installedHQ?: boolean
  lostRooms?: string[]
  hqFlood?: { turn: number; count: number; points: number }
  lastPurge?: number
  intent?: Intent
  boundary?: BoundaryIntent
  searched?: { source: string; uid: string; id: string }
  orderedDraw?: { source: string; cards: string[] }
  relocated?: boolean
  mirrorActions?: string[]
  distinctMode?: 'action' | 'gain'
  wageActions?: Record<string, number>
  corpStyle?: CorpStyle
  // Variable prices are chosen before play. The amount menu has no focus.
  variableCost?: string
  swapIce?: string
  nasirIce?: string
  blockOuter?: boolean
  testProgram?: string
  usedTools?: string[]
  cannotScore?: boolean
  disguised?: boolean
  disableBluff?: boolean
  bluffSlot?: number
  bluffFailed?: boolean
}

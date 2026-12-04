import type { Side } from '../types.ts'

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

export type Puzzle = {
  id: string
  title: string
  side: Side
  difficulty: 1 | 2 | 3 | 4
  art: string
  goal: string
  intel: string
  hints: [string, string]
  insight: string
  solution: string[]
  target:
    | { kind: 'score' | 'steal'; count?: number; card?: string; server?: string }
    | { kind: 'trash'; count?: number; card?: string }
    | { kind: 'points' | 'flatline' }
  clicks: number
  corp: Seat
  runner: Seat
  rig?: Slot[]
  servers?: { id: string; ice?: Slot[]; root?: Slot[] }[]
  flags?: Record<string, number>
}

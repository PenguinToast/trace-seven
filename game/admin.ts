import type { BugReport } from './protocol.ts'
import type { Side, Winner } from './types.ts'

export const adminPageSize = 20
const byStart = [['newest', 'Newest start'], ['oldest', 'Oldest start']] as const
const byActivity = ['activity', 'Latest activity'] as const
const gameKinds = [['', 'All games'], ['public', 'Public'], ['private', 'Private'], ['solo', 'Solo']] as const

// The first choice in each list is also the default for links and old clients.
export const adminSorts = {
  reports: [['newest', 'Newest report'], ['oldest', 'Oldest report']],
  replays: [...byStart, byActivity],
  live: [byActivity, ...byStart],
  users: [['newest', 'Newest user'], ['oldest', 'Oldest user'], ['name', 'Name A–Z']],
} as const
export const adminKinds = {
  reports: [['', 'All reports'], ['match', 'With match'], ['general', 'No match']],
  replays: gameKinds,
  live: gameKinds,
  users: [['', 'All roles'], ['admin', 'Admins'], ['player', 'Players']],
} as const

type Section = keyof typeof adminSorts
export type AdminRequest = {
  section: Section
  page: number
  asOf?: number
  query: string
  sort?: typeof adminSorts[Section][number][0]
  kind?: typeof adminKinds[Section][number][0]
  outcome?: 'live' | 'finished'
  recent?: boolean
  closed?: boolean
  user?: string
}

export type AdminUser = {
  id: string
  name: string
  role: 'player' | 'admin'
  created: number
  games: number
}

export type AdminGame = {
  id: string
  title: string
  at: number
  lastActiveAt: number
  online?: number
  corp: string
  runner: string
  corpId?: string
  runnerId?: string
  revision: number
  branch: number
  winner?: Winner
  reason?: string
  private: boolean
  solo: boolean
  expired: boolean
}

export type AdminReport = {
  id: string
  created: number
  closed?: number
  description: string
  reporter?: string
  user?: string
  context: Omit<BugReport, 'description' | 'position'> & {
    version: string
    release: number
    position?: NonNullable<BugReport['position']> & {
      side: Side
      revision: number
      status: 'live' | 'finished' | 'expired'
      recorded: boolean
    }
  }
}

export type AdminPage = {
  page: number
  total: number
  asOf: number
  more: boolean
  account?: AdminUser
  users: AdminUser[]
  games: AdminGame[]
  reports: AdminReport[]
}

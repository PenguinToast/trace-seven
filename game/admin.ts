import type { BugReport } from './protocol.ts'
import type { Side } from './types.ts'

export const adminPageSize = 20
export type AdminRequest = {
  section: 'reports' | 'replays' | 'live' | 'users'
  page: number
  asOf?: number
  query: string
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
  corp: string
  runner: string
  corpId?: string
  runnerId?: string
  revision: number
  branch: number
  winner?: Side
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

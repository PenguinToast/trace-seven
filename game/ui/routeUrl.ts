import type { PuzzleVisit } from './puzzleLibrary.ts'
import type { Heist, Prep } from '../heist/model.ts'
import type { Tape, WatchTarget } from '../protocol.ts'
import type { AdminRequest } from '../admin.ts'
import { matchQueryLimit } from '../protocol.ts'
import { pagePath, parsePath, validPathId, type Menu } from '../routes.ts'
import { invitedRoom, watchLink, watchPath } from './lobby/invite.ts'
import type { ReplayFile } from './table/replayFile.ts'

export type ArchivePosition = { query: string; status: number; page: number; asOf?: number; top: number }
export type ReplayStart = { move: number; perspective?: Tape['perspective']; previous?: boolean }
export type AdminTable = { match: string; mode: 'live' | 'replay'; report?: string; move?: number }
export const inbox: AdminRequest = { section: 'reports', page: 0, query: '' }
export type Route = { archive?: ArchivePosition; puzzles?: PuzzleVisit } & (
  | { page: Menu; admin?: AdminRequest; adminTable?: AdminTable; newArt?: string[]; room?: string; privateRoom?: boolean; signature?: string; runner?: Heist['runner']; invitation?: Heist['lender']; destination?: Prep; sponsor?: Heist['lender'] }
  | { page: 'file'; file: ReplayFile }
  | { page: 'shared'; match: string; key: string; move: number }
  | { page: 'table'; match: string; fromBriefing: boolean; fresh?: boolean; fromHistory?: boolean
      replay?: ReplayStart; viewing?: Omit<WatchTarget, 'match'> }
)

// History stores return context only. Opening a URL in another tab never
// depends on a prior visit, and no recording gets copied into history.state.
export type ReturnContext = { archive?: ArchivePosition; puzzles?: PuzzleVisit; fromBriefing?: boolean; fromHistory?: boolean
  adminRow?: string; fromDashboard?: boolean; adminAsOf?: number; userList?: AdminRequest }

// Keep report references and searches out of HTTP logs. No fragment grants access.
function readAdmin(hash: URLSearchParams, asOf?: number): Route {
  const tab = hash.get('tab'), user = hash.get('user'), page = hash.get('page')
  const section = tab === 'users' || tab === 'live' || tab === 'replays' ? tab : 'reports'
  const admin: AdminRequest = {
    section, query: (hash.get('q') ?? '').slice(0, matchQueryLimit),
    page: page && /^\d{1,8}$/.test(page) ? Number(page) : 0,
  }
  if (asOf !== undefined) admin.asOf = asOf
  if (section === 'reports' && hash.has('closed')) admin.closed = true
  if ((section === 'live' || section === 'replays') && user && /^[a-f0-9]{64}$/.test(user)) admin.user = user
  const live = hash.get('live'), replay = hash.get('replay'), report = hash.get('report'), move = hash.get('move')
  let adminTable: AdminTable | undefined
  if (validPathId(live)) adminTable = { mode: 'live', match: live }
  else if (validPathId(replay)) {
    adminTable = { mode: 'replay', match: replay }
    if (validPathId(report)) adminTable.report = report
    if (move && /^\d{1,9}$/.test(move)) adminTable.move = Number(move)
  }
  return { page: 'admin', admin, adminTable }
}

function adminUrl(filter = inbox, table?: AdminTable) {
  const hash = new URLSearchParams()
  if (filter.section !== 'reports') hash.set('tab', filter.section)
  if (filter.closed) hash.set('closed', '1')
  if (filter.user) hash.set('user', filter.user)
  if (filter.query) hash.set('q', filter.query)
  if (filter.page) hash.set('page', String(filter.page))
  if (table) {
    hash.set(table.mode, table.match)
    if (table.report) hash.set('report', table.report)
    if (table.move !== undefined) hash.set('move', String(table.move))
  }
  return pagePath({ page: 'admin' }) + (hash.size ? '#' + hash : '')
}

export function spectatorRoute({ match, ...viewing }: WatchTarget): Route {
  return { page: 'table', match, fromBriefing: false, viewing }
}

export function readRoute(url: URL, state?: ReturnContext | null): Route {
  const path = parsePath(url.pathname) ?? { page: 'home' }
  const hash = new URLSearchParams(url.hash.slice(1))
  if (path.page === 'admin') return readAdmin(hash, state?.adminAsOf)
  const raw = url.searchParams.get('move')
  const move = raw && /^\d{1,9}$/.test(raw) ? Number(raw) : 0
  if (path.page === 'shared') {
    const key = hash.get('key')
    return { ...path, key: validPathId(key) ? key : '', move }
  }
  const watch = watchLink(url)
  if (watch) return spectatorRoute(watch)
  const invite = invitedRoom(url)
  if (invite !== null) return { page: 'lobby', room: invite, privateRoom: true }
  const archive = state?.archive
  if (path.page === 'table') {
    const view = url.searchParams.get('view')
    const perspective = view === 'corp' || view === 'runner' || view === 'omni' ? view : undefined
    return { page: 'table', match: path.match, fromBriefing: !!state?.fromBriefing, fromHistory: state?.fromHistory,
      archive, puzzles: state?.puzzles, replay: path.replay ? { move, perspective } : undefined }
  }
  if (path.page === 'puzzles' && state?.puzzles) return { ...path, puzzles: state.puzzles }
  const room = hash.get('room')
  if ((path.page === 'lobby' || path.page === 'deck') && validPathId(room))
    return { page: path.page, room, privateRoom: true }
  return path.page === 'archive' ? { ...path, archive } : path
}

export function sharedReplayPath(match: string, key: string, move = 0) {
  return pagePath({ page: 'shared', match }) + (move ? '?move=' + move : '') + (key ? '#key=' + key : '')
}

export function routeUrl(route: Route): string {
  if (route.page === 'admin') return adminUrl(route.admin, route.adminTable)
  if (route.page === 'file') return pagePath({ page: 'archive' })
  if (route.page === 'shared') return sharedReplayPath(route.match, route.key, route.move)
  if (route.page === 'table') {
    const { match, viewing, replay } = route
    if (viewing) return watchPath({ match, ...viewing })
    const path = pagePath({ page: 'table', match, replay: !!replay })
    const query = new URLSearchParams()
    if (replay?.move) query.set('move', String(replay.move))
    if (replay?.perspective) query.set('view', replay.perspective)
    return path + (query.size ? '?' + query : '')
  }
  if (route.privateRoom && validPathId(route.room))
    return pagePath({ page: route.page }) + '#room=' + route.room
  return pagePath(route)
}

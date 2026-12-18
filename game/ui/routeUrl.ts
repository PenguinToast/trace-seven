import type { PuzzleVisit } from './puzzleLibrary.ts'
import type { Heist, Prep } from '../heist/model.ts'
import type { Tape, WatchTarget } from '../protocol.ts'
import { adminKinds, adminSorts, type AdminRequest } from '../admin.ts'
import { matchQueryLimit } from '../protocol.ts'
import { pagePath, parsePath, validPathId, type ProfileTab, type Menu, type PuzzlePage } from '../routes.ts'
import { invitedRoom, watchLink, watchPath } from './lobby/invite.ts'
import type { ReplayFile } from './table/replayFile.ts'

export type ArchivePosition = { query: string; status: number; page: number; asOf?: number; top: number }
type Position = { move: number; legacy?: boolean }
export type ReplayStart = Position & { perspective?: Tape['perspective']; fromEnd?: 0 | 1 }
export type AdminTable = Partial<Position> & { match: string; mode: 'live' | 'replay'; report?: string }
export const inbox: AdminRequest = { section: 'reports', page: 0, query: '' }
export type Route = { archive?: ArchivePosition; puzzles?: PuzzleVisit; playerKey?: string; fromProfile?: boolean; profileBack?: boolean } & (
  | { page: Menu; profileTab?: ProfileTab; profileDepth?: number
      puzzlePage?: PuzzlePage; admin?: AdminRequest; adminTable?: AdminTable; newArt?: string[]; room?: string; privateRoom?: boolean; joined?: string; signature?: string; runner?: Heist['runner']; invitation?: Heist['lender']; destination?: Prep; sponsor?: Heist['lender'] }
  | { page: 'file'; file: ReplayFile }
  | (Position & { page: 'shared'; match: string; key: string })
  | { page: 'table'; match: string; fromBriefing: boolean; fresh?: boolean; fromHistory?: boolean
      replay?: ReplayStart; viewing?: Omit<WatchTarget, 'match'> }
)

// History stores return context only. Opening a URL in another tab never
// depends on a prior visit, and no recording gets copied into history.state.
export type ReturnContext = { archive?: ArchivePosition; puzzles?: PuzzleVisit; fromBriefing?: boolean; fromHistory?: boolean; fromProfile?: boolean; profileBack?: boolean
  profileDepth?: number; achievementDepth?: number
  adminRow?: string; fromDashboard?: boolean; adminAsOf?: number; userList?: AdminRequest }

// A pre-v3 move counted timing-only decisions. Keep it distinct until
// the server resolves the bookmark against the authorized replay branch.
function position(params: URLSearchParams): Position | undefined {
  const legacy = !params.has('step')
  const raw = params.get(legacy ? 'move' : 'step')
  if (!raw || !/^\d{1,9}$/.test(raw)) return
  return legacy ? { move: Number(raw), legacy } : { move: Number(raw) }
}

// Keep report references and searches out of HTTP logs. No fragment grants access.
function readAdmin(hash: URLSearchParams, asOf?: number): Route {
  const tab = hash.get('tab'), user = hash.get('user'), page = hash.get('page')
  const section = tab === 'users' || tab === 'live' || tab === 'replays' ? tab : 'reports'
  const admin: AdminRequest = {
    section, query: (hash.get('q') ?? '').slice(0, matchQueryLimit),
    page: page && /^\d{1,8}$/.test(page) ? Number(page) : 0,
  }
  const sort = adminSorts[section].find(([key]) => key === hash.get('sort'))?.[0]
  const kind = adminKinds[section].find(([key]) => key === hash.get('kind'))?.[0]
  const outcome = hash.get('outcome')
  if (sort && sort !== adminSorts[section][0][0]) admin.sort = sort
  if (kind) admin.kind = kind
  if (section === 'live' && hash.get('recent') === '1') admin.recent = true
  if (section === 'replays' && (outcome === 'live' || outcome === 'finished')) admin.outcome = outcome
  if (asOf !== undefined) admin.asOf = asOf
  if (section === 'reports' && hash.has('closed')) admin.closed = true
  if ((section === 'live' || section === 'replays') && user && /^[a-f0-9]{64}$/.test(user)) admin.user = user
  const live = hash.get('live'), replay = hash.get('replay'), report = hash.get('report')
  let adminTable: AdminTable | undefined
  if (validPathId(live)) adminTable = { mode: 'live', match: live }
  else if (validPathId(replay)) {
    adminTable = { mode: 'replay', match: replay, ...position(hash) }
    if (validPathId(report)) adminTable.report = report
  }
  return { page: 'admin', admin, adminTable }
}

function adminUrl(filter = inbox, table?: AdminTable) {
  const hash = new URLSearchParams()
  if (filter.section !== 'reports') hash.set('tab', filter.section)
  if (filter.closed) hash.set('closed', '1')
  if (filter.kind) hash.set('kind', filter.kind)
  if (filter.outcome) hash.set('outcome', filter.outcome)
  if (filter.recent) hash.set('recent', '1')
  if (filter.sort && filter.sort !== adminSorts[filter.section][0][0]) hash.set('sort', filter.sort)
  if (filter.user) hash.set('user', filter.user)
  if (filter.query) hash.set('q', filter.query)
  if (filter.page) hash.set('page', String(filter.page))
  if (table) {
    hash.set(table.mode, table.match)
    if (table.report) hash.set('report', table.report)
    if (table.move !== undefined) hash.set(table.legacy ? 'move' : 'step', String(table.move))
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
  if (path.page === 'profile') {
    const key = hash.get('key')
    // A visitor link never opens an owner-only panel, even with an invalid key.
    if (key !== null) return { page: 'profile', playerKey: validPathId(key) ? key : '' }
    if (path.profileTab) {
      // Older tabs used a separate return depth for the two achievements links.
      const depth = state?.profileDepth ?? (path.profileTab !== 'personalize' ? state?.achievementDepth : undefined)
      return { ...path, profileDepth: depth }
    }
    return { ...path, profileBack: state?.profileBack }
  }
  if (path.page === 'puzzles' && path.puzzlePage?.section === 'play') {
    const key = hash.get('key')
    return validPathId(key) ? { ...path, puzzlePage: { ...path.puzzlePage, key } } : path
  }
  const cursor = position(url.searchParams) ?? { move: 0 }
  if (path.page === 'shared') {
    const key = hash.get('key')
    return { ...path, key: validPathId(key) ? key : '', ...cursor }
  }
  const watch = watchLink(url)
  if (watch) return spectatorRoute(watch)
  const invite = invitedRoom(url)
  if (invite !== null) return { page: 'lobby', room: invite, privateRoom: true }
  const archive = state?.archive
  if (path.page === 'table') {
    const view = url.searchParams.get('view')
    const perspective = view === 'corp' || view === 'runner' || view === 'omni' ? view : undefined
    const replay: ReplayStart | undefined = path.replay ? { ...cursor, perspective } : undefined
    // The result screen can bookmark the final moves before the tape arrives.
    // Playback replaces this relative step with the resolved step number.
    const step = url.searchParams.get('step')
    if (replay && (step === 'last' || step === 'last-1')) replay.fromEnd = step === 'last' ? 0 : 1
    return { page: 'table', match: path.match, fromBriefing: !!state?.fromBriefing, fromHistory: state?.fromHistory, fromProfile: state?.fromProfile,
      archive, puzzles: state?.puzzles, replay }
  }
  if (path.page === 'puzzles' && state?.puzzles) return { ...path, puzzles: state.puzzles }
  const joined = hash.get('joined')
  if (path.page === 'lobby' && joined && /^[a-f0-9]{64}$/.test(joined))
    return { page: 'lobby', joined }
  const room = hash.get('room')
  if ((path.page === 'lobby' || path.page === 'deck') && validPathId(room))
    return { page: path.page, room, privateRoom: true }
  return path.page === 'archive' ? { ...path, archive } : path
}

export function sharedReplayPath(match: string, key: string, move = 0, legacy = false) {
  return pagePath({ page: 'shared', match }) + (move ? (legacy ? '?move=' : '?step=') + move : '') + (key ? '#key=' + key : '')
}

export function routeUrl(route: Route): string {
  if (route.page === 'lobby' && route.joined) return pagePath({ page: 'lobby' }) + '#joined=' + route.joined
  if (route.page === 'profile' && route.playerKey !== undefined)
    return pagePath({ page: 'profile' }) + '#key=' + encodeURIComponent(route.playerKey)
  if (route.page === 'puzzles' && route.puzzlePage?.section === 'play' && validPathId(route.puzzlePage.key))
    return pagePath(route) + '#key=' + route.puzzlePage.key
  if (route.page === 'admin') return adminUrl(route.admin, route.adminTable)
  if (route.page === 'file') return pagePath({ page: 'archive' })
  if (route.page === 'shared') return sharedReplayPath(route.match, route.key, route.move, route.legacy)
  if (route.page === 'table') {
    const { match, viewing, replay } = route
    if (viewing) return watchPath({ match, ...viewing })
    const path = pagePath({ page: 'table', match, replay: !!replay })
    const query = new URLSearchParams()
    if (replay?.fromEnd !== undefined) query.set('step', replay.fromEnd ? 'last-1' : 'last')
    else if (replay?.move) query.set(replay.legacy ? 'move' : 'step', String(replay.move))
    if (replay?.perspective) query.set('view', replay.perspective)
    return path + (query.size ? '?' + query : '')
  }
  if (route.privateRoom && validPathId(route.room))
    return pagePath({ page: route.page }) + '#room=' + route.room
  return pagePath(route)
}

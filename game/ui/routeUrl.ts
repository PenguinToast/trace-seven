import type { PuzzleVisit } from './puzzleLibrary.ts'
import type { Heist, Prep } from '../heist/model.ts'
import type { Tape, WatchTarget } from '../protocol.ts'
import { pagePath, parsePath, validPathId, type Menu } from '../routes.ts'
import { invitedRoom, watchLink, watchPath } from './lobby/invite.ts'
import type { ReplayFile } from './table/replayFile.ts'

export type ArchivePosition = { query: string; status: number; page: number; top: number }
export type ReplayStart = { move: number; perspective?: Tape['perspective']; previous?: boolean }
export type Route = { archive?: ArchivePosition; puzzles?: PuzzleVisit } & (
  | { page: Menu; newArt?: string[]; room?: string; privateRoom?: boolean; signature?: string; runner?: Heist['runner']; invitation?: Heist['lender']; destination?: Prep; sponsor?: Heist['lender'] }
  | { page: 'file'; file: ReplayFile }
  | { page: 'shared'; match: string; key: string; move: number }
  | { page: 'table'; match: string; fromBriefing: boolean; fresh?: boolean; fromHistory?: boolean
      replay?: ReplayStart; viewing?: Omit<WatchTarget, 'match'> }
)

// History stores return context only. Opening a URL in another tab never
// depends on a prior visit, and no recording gets copied into history.state.
export type ReturnContext = { archive?: ArchivePosition; puzzles?: PuzzleVisit; fromBriefing?: boolean; fromHistory?: boolean }

export function spectatorRoute({ match, ...viewing }: WatchTarget): Route {
  return { page: 'table', match, fromBriefing: false, viewing }
}

export function readRoute(url: URL, state?: ReturnContext | null): Route {
  const path = parsePath(url.pathname) ?? { page: 'home' }
  const hash = new URLSearchParams(url.hash.slice(1))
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

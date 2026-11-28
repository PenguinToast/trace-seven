import { useEffect, useMemo, useRef, useState } from 'react'
import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import { retiredChapter, type Brief, type CardBack, type Perspective } from '../protocol.ts'
import { getChapter, type Flags } from '../story/index.ts'
import { exercise, pendingLesson, type Exercise } from '../story/course.ts'
import { boardCommand, rpc, type Connection } from './client.ts'
import { invitedRoom, validRoom, watchLink, watchPath } from './lobby/invite.ts'
import { tab } from './storage.ts'
import { importReplay } from './table/importReplay.ts'
import type { ReplayFile } from './table/replayFile.ts'

export const destinations = {
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
}
type Menu = keyof typeof destinations | 'home' | 'camp'
export type ArchivePosition = { query: string; status: number; count: number; top: number }
type Route = { page: Menu; room?: string; archive?: ArchivePosition } | {
  page: 'file'; file: ReplayFile; archive: ArchivePosition
} | {
  page: 'table'; match: string; fromBriefing: boolean
  fromHistory?: 'board' | 'replay'
  archive?: ArchivePosition
  viewing?: { fullKey?: string; perspective: Perspective }
}
type Popup = 'learn' | 'help' | 'settings'
type Solo =
  | { puzzle: string }
  | { deck: Deck; enemy: Deck | string; side: Side; level: number }
  | { runId: string; chapter: number; side: Side; level: number; flags?: Flags; deck?: Deck }
  | { runId: 'lessons'; lesson: Exercise['key']; side: Side; level: 0 }
export type StartSolo = (setup: Solo) => void

function initialRoute(): Route {
  const watch = watchLink(new URL(location.href))
  if (watch) return spectatorRoute(watch.match, watch.fullKey, watch.perspective)
  const invite = invitedRoom(new URL(location.href))
  if (invite !== null) return { page: 'lobby', room: invite }
  const page = tab.get('page')
  if (page === 'lobby' || page === 'deck') return { page, room: tab.get('room') || undefined }
  const match = tab.get('match')
  if (page === 'table' && match) return { page, match, fromBriefing: tab.get('lessonFromBriefing') === match }
  if (page === 'camp' || (page && Object.hasOwn(destinations, page))) return { page: page as Menu }
  return { page: 'home' }
}

function spectatorRoute(match: string, fullKey?: string, perspective: Perspective = fullKey ? 'omni' : 'public'): Route {
  return { page: 'table', match, fromBriefing: false, viewing: { fullKey, perspective } }
}

export function matchTitle(b: Brief) {
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  if (b.runId === 'lessons') return exercise(b)?.name ?? b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}

export function useNavigation(conn: Connection, cardBack: CardBack) {
  const [route, navigate] = useState(initialRoute)
  const [popup, open] = useState<Popup>()
  const starting = useRef(false)
  const games = useMemo(() => conn.lobby.games.filter(g => !g.puzzle).sort((a, b) => b.at - a.at), [conn.lobby.games])

  function go(page: Menu) {
    navigate({ page, archive: page === 'archive' ? route.archive : undefined })
  }
  function room(id: string, page: 'lobby' | 'deck' = 'lobby') {
    open(undefined)
    navigate({ page, room: id })
  }
  useEffect(() => {
    function invite() {
      const link = watchLink(new URL(location.href))
      if (link) return spectate(link.match, link.fullKey, link.perspective)
      const id = invitedRoom(new URL(location.href))
      if (id !== null) room(id)
    }
    window.addEventListener('hashchange', invite)
    return () => window.removeEventListener('hashchange', invite)
  }, [])
  function watch(match: string, fromBriefing = false) {
    open(undefined)
    window.scrollTo(0, 0)
    navigate({ page: 'table', match, fromBriefing })
  }
  function historyMatch(match: string, fromHistory: 'board' | 'replay', archive: ArchivePosition) {
    window.scrollTo(0, 0)
    navigate({ page: 'table', match, fromBriefing: false, fromHistory, archive })
  }
  async function historyFile(input: File, archive: ArchivePosition) {
    const file = await importReplay(input)
    // Ignore a decode that finishes after the player has left history.
    navigate(current => current === route ? { page: 'file', file, archive } : current)
  }
  function spectate(match: string, fullKey?: string, perspective?: Perspective) {
    open(undefined)
    navigate(spectatorRoute(match, fullKey, perspective))
  }
  async function solo(setup: Solo, fromBriefing = false) {
    if (starting.current) return
    starting.current = true
    try {
      watch(await rpc<string>('solo', { ...setup, cardBack }), fromBriefing)
    } finally {
      starting.current = false
    }
  }
  async function soloRematch(b: Brief) {
    watch(await boardCommand<string>(b, 'rematch', { cardBack }))
  }
  function startLesson({ key, side }: Exercise) {
    const active = pendingLesson(games, key)
    const fromBriefing = route.page === 'camp' || (route.page === 'table' && route.fromBriefing)
    if (active) watch(active.id, fromBriefing)
    else solo({ runId: 'lessons', lesson: key, side, level: 0 }, fromBriefing)
  }

  useEffect(() => {
    const viewing = route.page === 'table' && route.viewing
    tab.set('page', viewing ? 'lobby' : route.page === 'file' ? 'archive' : route.page)
    const id = 'room' in route && route.room
    tab.set('room', id && validRoom(id) ? id : null)
    if (viewing && route.page === 'table') {
      const path = watchPath(route.match, viewing.fullKey, viewing.perspective)
      if (location.pathname + location.hash !== path) history.replaceState(null, '', path)
      return
    }
    if (watchLink(new URL(location.href))) history.replaceState(null, '', '/')
    const invite = invitedRoom(new URL(location.href))
    // Signing in clears this tab's previous seat. Keep the invite in
    // the fragment until the visitor joins or navigates elsewhere.
    if (invite !== null) {
      const keep = id && invite === id && validRoom(id) && !conn.lobby.rooms.some(r => r.id === id && r.side)
      const path = keep ? '/#invite=' + id : '/'
      if (location.search || location.pathname + location.hash !== path) history.replaceState(null, '', path)
    }
  }, [route, conn.lobby.rooms])
  useEffect(() => {
    if (route.page !== 'table') return
    if (route.viewing) {
      if (!conn.online) return
      let active = true
      conn.spectate(route.match, route.viewing.perspective, route.viewing.fullKey).catch(e => {
        if (!active) return
        conn.report(e.message)
        go('lobby')
      })
      return () => { active = false }
    }
    tab.set('match', route.match)
    tab.set('lessonFromBriefing', route.fromBriefing ? route.match : null)
    if (!conn.online) return
    let current = true
    conn.watch(route.match).catch((e) => {
      if (!current) return
      conn.report(e.message)
      go(route.fromHistory ? 'archive' : 'home')
    })
    return () => { current = false }
  }, [route, conn.online])

  const following = route.page === 'table' && route.viewing ? route.match : undefined
  useEffect(() => {
    if (following) return () => conn.unfollow(following)
  }, [following])
  useEffect(() => {
    if (following && following === conn.closed) {
      conn.report('Viewing has closed for this watch link.')
      go('lobby')
    }
  }, [following, conn.closed])

  return { route, popup, open, games, go, room, watch, historyMatch, historyFile, spectate, solo, soloRematch, startLesson }
}

export type Navigation = ReturnType<typeof useNavigation>

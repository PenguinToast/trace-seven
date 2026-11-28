import { useEffect, useMemo, useRef, useState } from 'react'
import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import { retiredChapter, type Brief } from '../protocol.ts'
import { getChapter, type Flags } from '../story/index.ts'
import { exercise, pendingLesson, type Exercise } from '../story/course.ts'
import { rpc, type Connection } from './client.ts'
import { invitedRoom, validRoom } from './lobby/invite.ts'
import { tab } from './storage.ts'

export const destinations = {
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
}
type Menu = keyof typeof destinations | 'home' | 'camp'
type Route = { page: Menu; room?: string } | { page: 'table'; match: string; fromBriefing: boolean }
type Popup = 'learn' | 'help' | 'settings'
type Solo =
  | { puzzle: string }
  | { deck: Deck; enemy: Deck | string; side: Side; level: number }
  | { runId: string; chapter: number; side: Side; level: number; flags?: Flags; deck?: Deck }
  | { runId: 'lessons'; lesson: Exercise['key']; side: Side; level: 0 }
export type StartSolo = (setup: Solo) => void

function initialRoute(): Route {
  const invite = invitedRoom(new URL(location.href))
  if (invite !== null) return { page: 'lobby', room: invite }
  const page = tab.get('page')
  if (page === 'lobby' || page === 'deck') return { page, room: tab.get('room') || undefined }
  const match = tab.get('match')
  if (page === 'table' && match) return { page, match, fromBriefing: tab.get('lessonFromBriefing') === match }
  if (page === 'camp' || (page && Object.hasOwn(destinations, page))) return { page: page as Menu }
  return { page: 'home' }
}

export function matchTitle(b: Brief) {
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  if (b.runId === 'lessons') return exercise(b)?.name ?? b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}

export function useNavigation(conn: Connection) {
  const [route, navigate] = useState(initialRoute)
  const [popup, open] = useState<Popup>()
  const starting = useRef(false)
  const games = useMemo(() => conn.lobby.games.filter(g => !g.puzzle).sort((a, b) => b.at - a.at), [conn.lobby.games])

  function go(page: Menu) {
    navigate({ page })
  }
  function room(id: string, page: 'lobby' | 'deck' = 'lobby') {
    open(undefined)
    navigate({ page, room: id })
  }
  useEffect(() => {
    function invite() {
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
  async function solo(setup: Solo, fromBriefing = false) {
    if (starting.current) return
    starting.current = true
    try {
      watch(await rpc<string>('solo', setup), fromBriefing)
    } finally {
      starting.current = false
    }
  }
  function startLesson({ key, side }: Exercise) {
    const active = pendingLesson(games, key)
    const fromBriefing = route.page === 'camp' || (route.page === 'table' && route.fromBriefing)
    if (active) watch(active.id, fromBriefing)
    else solo({ runId: 'lessons', lesson: key, side, level: 0 }, fromBriefing)
  }

  useEffect(() => {
    tab.set('page', route.page)
    const id = route.page !== 'table' && route.room
    tab.set('room', id && validRoom(id) ? id : null)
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
    tab.set('match', route.match)
    tab.set('lessonFromBriefing', route.fromBriefing ? route.match : null)
    if (!conn.online) return
    let current = true
    conn.watch(route.match).catch((e) => {
      if (!current) return
      conn.report(e.message)
      go('home')
    })
    return () => { current = false }
  }, [route, conn.online])

  return { route, popup, open, games, go, room, watch, solo, startLesson }
}

export type Navigation = ReturnType<typeof useNavigation>

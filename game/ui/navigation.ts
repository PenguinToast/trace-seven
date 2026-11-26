import { useEffect, useMemo, useRef, useState } from 'react'
import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import { retiredChapter, type Brief } from '../protocol.ts'
import { getChapter, type Flags } from '../story/index.ts'
import { exercise, pendingLesson } from './campaign/learning.tsx'
import { rpc, type Connection } from './client.ts'
import { tab } from './storage.ts'

export const destinations = {
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
}
type Menu = keyof typeof destinations | 'home' | 'camp'
type Route = { page: Menu } | { page: 'table'; match: string }
type Popup = 'learn' | 'help' | 'settings'
type Solo =
  | { puzzle: string }
  | { deck: Deck; enemy: Deck | string; side: Side; level: number }
  | { runId: string; chapter?: number; side: Side; level: number; guided?: boolean; flags?: Flags; deck?: Deck }
export type StartSolo = (setup: Solo) => void

function initialRoute(): Route {
  if (location.search || location.hash.startsWith('#invite=')) return { page: 'lobby' }
  const page = tab.get('page')
  const match = tab.get('match')
  if (page === 'table' && match) return { page, match }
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
  function watch(match: string) {
    open(undefined)
    window.scrollTo(0, 0)
    navigate({ page: 'table', match })
  }
  async function solo(setup: Solo) {
    if (starting.current) return
    starting.current = true
    try {
      watch(await rpc<string>('solo', setup))
    } finally {
      starting.current = false
    }
  }
  function startLesson(side: Side, chapter?: number) {
    const active = pendingLesson(games, side, chapter)
    if (active) watch(active.id)
    else solo({ runId: 'lessons', side, chapter, guided: true, level: 0 })
  }

  useEffect(() => {
    tab.set('page', route.page)
    if (route.page !== 'table') return
    tab.set('match', route.match)
    if (!conn.online) return
    let current = true
    conn.watch(route.match).catch((e) => {
      if (!current) return
      conn.report(e.message)
      go('home')
    })
    return () => { current = false }
  }, [route, conn.online])

  return { route, popup, open, games, go, watch, solo, startLesson }
}

export type Navigation = ReturnType<typeof useNavigation>

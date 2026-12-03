import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import type { Brief, CardBack, Perspective } from '../protocol.ts'
import type { Flags } from '../story/index.ts'
import type { Collection, Heist, heistEdition, Prep, Security } from '../heist/model.ts'
import { pendingLesson, type Exercise } from '../story/course.ts'
import { boardCommand, rpc, type Connection } from './client.ts'
import { invitedRoom, validRoom, watchLink, watchPath } from './lobby/invite.ts'
import { tab } from './storage.ts'
import { importReplay } from './table/importReplay.ts'
import type { ReplayFile } from './table/replayFile.ts'

export { matchTitle } from '../matchSearch.ts'

export const destinations = {
  heist: 'Heist',
  safehouse: 'Heist · Safehouse',
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
}
type Menu = keyof typeof destinations | 'home' | 'camp'
export type ArchivePosition = { query: string; status: number; page: number; top: number }
type Route = { page: Menu; newArt?: string[]; room?: string; archive?: ArchivePosition; signature?: string; runner?: Heist['runner']; invitation?: Heist['lender']; destination?: Prep; sponsor?: Heist['lender'] } | {
  page: 'file'; file: ReplayFile; archive: ArchivePosition
} | {
  page: 'table'; match: string; fromBriefing: boolean; fresh?: boolean
  fromHistory?: 'board' | 'replay'
  archive?: ArchivePosition
  viewing?: { fullKey?: string; perspective: Perspective }
}
type Popup = 'learn' | 'help' | 'settings' | 'report'
type Solo =
  | { puzzle: string }
  | { heist: { edition: typeof heistEdition; contact?: Heist['lender']; lender?: Heist['lender']; collection?: Collection; runner: Heist['runner']; sideboard?: string[]; signature: string; security: Security; gear?: string[]; job: Prep; attempt: number } |
      { previous: string; job?: Prep; reward?: string; focus?: string; lead?: string; gear?: string[]; sideboard?: string[] } }
  | { deck: Deck; enemy: Deck | string; side: Side; level: number }
  | { runId: string; chapter: number; side: Side; level: number; flags?: Flags; deck?: Deck }
  | { runId: 'lessons'; lesson: Exercise['key']; side: Side; level: 0 }
export type StartSolo = (setup: Solo) => void

function initialRoute(): Route {
  const url = new URL(location.href)
  // An external sign-in round trip can lose the fragment. Only recover
  // destinations from this tab, and always prefer a freshly opened link.
  const pending = tab.get('onlineDestination')
  if (!url.hash && invitedRoom(url) === null && pending) {
    if (pending === 'lobby') return { page: 'lobby' }
    url.hash = pending
  }
  const watch = watchLink(url)
  if (watch) return spectatorRoute(watch.match, watch.fullKey, watch.perspective)
  const invite = invitedRoom(url)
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

export function useNavigation(conn: Connection, cardBack: CardBack) {
  const [route, navigate] = useState(initialRoute)
  const [popup, open] = useState<Popup | undefined>(() => tab.get('reportAfterLogin') ? 'report' : undefined)
  useEffect(() => {
    tab.set('reportAfterLogin', !conn.user && popup === 'report' ? '1' : null)
  }, [popup, conn.user])
  const starting = useRef(false)
  const games = useMemo(() => conn.lobby.games.filter(g => !g.puzzle).sort((a, b) => b.at - a.at), [conn.lobby.games])

  // Reset document scroll before the new screen paints. Seat flips and
  // dialogs stay put. History restores its own position once rows arrive.
  const place = route.page === 'table' ? route.match : 'room' in route ? route.room : undefined
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [route.page, place])

  function go(page: Menu) {
    navigate({ page, archive: page === 'archive' ? route.archive : undefined })
  }
  function debrief(newArt: string[]) {
    navigate({ page: 'safehouse', newArt })
  }
  function planWith(signature: string, invitation?: Heist['lender'], destination?: Prep, sponsor?: Heist['lender']) {
    navigate({ page: 'heist', signature, invitation, destination, sponsor })
  }
  function planAs(runner: Heist['runner'], signature?: string) {
    navigate({ page: 'heist', runner, signature })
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
    navigate({ page: 'table', match, fromBriefing })
  }
  // This flag belongs only to the navigation that dealt the match. Restoring
  // the route from session storage or following a Resume link never sets it.
  function enterMatch(match: string, fromBriefing = false) {
    open(undefined)
    navigate({ page: 'table', match, fromBriefing, fresh: true })
  }
  function historyMatch(match: string, fromHistory: 'board' | 'replay', archive: ArchivePosition) {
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
  async function deal(start: () => Promise<string>, fromBriefing = false) {
    if (starting.current) return
    starting.current = true
    try {
      enterMatch(await start(), fromBriefing)
    } finally {
      starting.current = false
    }
  }
  function solo(setup: Solo, fromBriefing = false) {
    return deal(() => rpc<string>('solo', { ...setup, cardBack }), fromBriefing)
  }
  function soloRematch(b: Brief) {
    return deal(() => boardCommand<string>(b, 'rematch', { cardBack }))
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
      tab.set('onlineDestination', conn.user ? null : path.slice(1))
      if (location.pathname + location.hash !== path) history.replaceState(null, '', path)
      return
    }
    if (watchLink(new URL(location.href))) history.replaceState(null, '', '/')
    const roomHash = id && validRoom(id) ? '#invite=' + id : undefined
    const restored = roomHash && tab.get('onlineDestination') === roomHash
    const invite = invitedRoom(new URL(location.href)) ?? (restored ? id : null)
    tab.set('onlineDestination', !conn.user && (route.page === 'lobby' || id) ? roomHash ?? 'lobby' : null)
    // Signing in clears this tab's previous seat. Keep the invite in
    // the fragment until the visitor joins or navigates elsewhere.
    if (invite !== null) {
      const keep = id && invite === id && validRoom(id) && !conn.lobby.rooms.some(r => r.id === id && r.side)
      const path = keep ? '/#invite=' + id : '/'
      if (location.search || location.pathname + location.hash !== path) history.replaceState(null, '', path)
    }
  }, [route, conn.user, conn.lobby.rooms])
  useEffect(() => {
    if (route.page !== 'table') return
    if (route.viewing) {
      if (!conn.user || !conn.online) return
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
  }, [route, conn.online, conn.user])

  const following = conn.user && route.page === 'table' && route.viewing ? route.match : undefined
  useEffect(() => {
    if (following) return () => conn.unfollow(following)
  }, [following])
  useEffect(() => {
    if (following && following === conn.closed) {
      conn.report('Viewing has closed for this watch link.')
      go('lobby')
    }
  }, [following, conn.closed])

  return { route, popup, open, games, go, debrief, planWith, planAs, room, watch, enterMatch, historyMatch, historyFile, spectate, solo, soloRematch, startLesson }
}

export type Navigation = ReturnType<typeof useNavigation>

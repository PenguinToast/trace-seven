import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { PuzzleVisit } from './puzzleLibrary.ts'
import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import type { Appearance } from '../appearance.ts'
import { matchErrors, type Brief, type MatchHistoryPage, type WatchTarget } from '../protocol.ts'
import type { Flags } from '../story/index.ts'
import type { Collection, Heist, heistEdition, Prep, Security } from '../heist/model.ts'
import { pendingLesson, type Exercise } from '../story/course.ts'
import { boardCommand, rpc, type Connection } from './client.ts'
import type { AchievementTab, Menu, PuzzlePage } from '../routes.ts'
import type { AdminRequest } from '../admin.ts'
import type { AdminTable } from './routeUrl.ts'
import { readRoute, routeUrl, spectatorRoute, type Route, type ReturnContext, type ArchivePosition, type ReplayStart } from './routeUrl.ts'
import { tab } from './storage.ts'
import { importReplay } from './table/importReplay.ts'
export type { ArchivePosition } from './routeUrl.ts'

export { matchTitle } from '../matchSearch.ts'

export const destinations = {
  heist: 'Heist',
  safehouse: 'Heist · Safehouse',
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
  profile: 'Player profile',
  admin: 'Admin',
}
type Popup = 'learn' | 'help' | 'tips' | 'settings' | 'report'
type Solo =
  | { puzzle: string }
  | { heist: { edition: typeof heistEdition; contact?: Heist['lender']; lender?: Heist['lender']; collection?: Collection; runner: Heist['runner']; sideboard?: string[]; signature: string; security: Security; gear?: string[]; job: Prep; attempt: number } |
      { previous: string; job?: Prep; reward?: string; focus?: string; lead?: string; gear?: string[]; sideboard?: string[] } }
  | { deck: Deck; enemy: Deck | string; side: Side; level: number }
  | { runId: string; chapter: number; side: Side; level: number; flags?: Flags; deck?: Deck }
  | { runId: 'lessons'; lesson: Exercise['key']; side: Side; level: 0 }
export type StartSolo = (setup: Solo) => void

function browserRoute() {
  return readRoute(new URL(location.href), history.state)
}

function address() {
  return location.pathname + location.search + location.hash
}

function context(route: Route): ReturnContext {
  const { archive, puzzles } = route
  if (route.page === 'profile') return route.achievementTab
    ? { achievementDepth: route.achievementDepth } : { profileBack: route.profileBack }
  if (route.page === 'admin') {
    const state: ReturnContext | undefined = routeUrl(route) === address() ? history.state : undefined
    return { adminRow: state?.adminRow, fromDashboard: state?.fromDashboard, userList: state?.userList,
      adminAsOf: route.admin?.asOf }
  }
  if (route.page !== 'table') return { archive, puzzles }
  return { archive, puzzles, fromBriefing: route.fromBriefing, fromHistory: route.fromHistory, fromProfile: route.fromProfile }
}

export function useNavigation(conn: Connection, { cardBack, cardAnimations }: Pick<Appearance, 'cardBack' | 'cardAnimations'>) {
  const [route, setRoute] = useState(browserRoute)
  const current = useRef(route)
  const [privateMatch, signIn] = useState<string>()
  // Consume the guide's deep link once. The normal initial URL cleanup below
  // removes the fragment so closing the dialog leaves an ordinary home page.
  const [popup, open] = useState<Popup | undefined>(() => tab.get('reportAfterLogin') ? 'report'
    : route.page === 'home' && location.hash === '#learn' ? 'learn' : undefined)
  useEffect(() => {
    tab.set('reportAfterLogin', !conn.user && popup === 'report' ? '1' : null)
  }, [popup, conn.user])
  const starting = useRef(false)
  const games = useMemo(() => conn.lobby.games.filter(g => !g.puzzle).sort((a, b) => b.at - a.at), [conn.lobby.games])
  // Keep only the last page, for the lifetime of this account session.
  // Private match summaries must never enter browser history or storage.
  const historyPage = useRef<{ filter: Omit<ArchivePosition, 'top'>; results: MatchHistoryPage }>(undefined)

  // Reset document scroll before the new screen paints. Seat flips and
  // dialogs stay put. History may already have restored its position.
  const place = route.page === 'table' ? route.match : route.page === 'puzzles' || route.page === 'profile' ? routeUrl(route)
    : 'room' in route ? route.room : undefined
  useLayoutEffect(() => {
    if (route.page !== 'archive' || !route.archive?.top) window.scrollTo(0, 0)
  }, [route.page, place])

  function navigate(next: Route, replace = false) {
    const path = routeUrl(next)
    // History search and page numbers stay in this tab's history state.
    const pageTurn = next.page === 'archive' && route.page === 'archive' && next.archive?.page !== route.archive?.page
    const method = replace || (!pageTurn && address() === path) ? 'replaceState' : 'pushState'
    history[method](context(next), '', path)
    open(undefined)
    conn.showMatchIssue(undefined)
    current.current = next
    setRoute(next)
  }

  useLayoutEffect(() => {
    // A legacy query invite is converted into a fragment immediately.
    // Don't push another entry when the browser restores a previous one.
    const saved = history.scrollRestoration
    history.scrollRestoration = 'manual'
    function restore(event: Event) {
      // Traversing a fragment can fire both events for the same entry.
      if (event.type === 'hashchange' && address() === routeUrl(current.current)) return
      const hash = new URLSearchParams(location.hash.slice(1))
      if (hash.has('verify') || hash.has('google-email')) return
      const next = browserRoute()
      navigate(next, true)
    }
    const initial = routeUrl(current.current)
    if (address() !== initial) history.replaceState(context(current.current), '', initial)
    window.addEventListener('popstate', restore)
    window.addEventListener('hashchange', restore)
    return () => {
      history.scrollRestoration = saved
      window.removeEventListener('popstate', restore)
      window.removeEventListener('hashchange', restore)
    }
  }, [])

  // A push carries no seat invitation. Resolve the fragment only against
  // the signed-in player's own seats, after their first directory arrives.
  useEffect(() => {
    if (route.page !== 'lobby' || !route.joined || !conn.user || !conn.lobbyReady || !conn.online) return
    const seat = conn.lobby.rooms.find(room => room.side && room.joinKey === route.joined)
    if (seat?.match) navigate({ page: 'table', match: seat.match, fromBriefing: false }, true)
    else if (seat) navigate({ page: 'lobby', room: seat.id, privateRoom: seat.private }, true)
    else go('lobby', true)
  }, [route, conn.user, conn.lobbyReady, conn.online, conn.lobby.rooms])

  function go(page: Menu, replace = false) {
    navigate({ page, archive: page === 'archive' ? route.archive : undefined,
      profileBack: page === 'profile' && !replace && !route.fromProfile && route.page !== 'file',
      puzzlePage: page === 'puzzles' && route.puzzles?.section ? { section: route.puzzles.section } : undefined,
      puzzles: page === 'puzzles' ? route.puzzles : undefined }, replace)
  }
  // Browser Back traverses tabs. The page's Back button goes straight
  // to the profile, where the original return context is still intact.
  function browseAchievements(achievementTab: AchievementTab) {
    if (route.page !== 'profile' || route.playerKey !== undefined || route.achievementTab === achievementTab) return
    const depth = route.achievementTab ? route.achievementDepth : 0
    navigate({ page: 'profile', achievementTab, achievementDepth: depth === undefined ? undefined : depth + 1 })
  }
  function leaveAchievements() {
    const depth = route.page === 'profile' && route.achievementDepth
    if (depth && depth < history.length) history.go(-depth)
    else go('profile', true)
  }
  function browsePuzzles(puzzlePage?: PuzzlePage, replace = false) {
    if (current.current === route) navigate({ page: 'puzzles', puzzlePage }, replace)
  }
  function browseAdmin(admin: AdminRequest, adminTable?: AdminTable, row?: string) {
    const origin = route.page === 'admin' ? route.admin : undefined
    const userList = origin?.section === 'users'
      ? { ...origin, asOf: history.state?.adminAsOf } : history.state?.userList
    if (row) history.replaceState({ ...history.state, adminRow: row }, '')
    navigate({ page: 'admin', admin, adminTable })
    if (adminTable || (admin.user && userList))
      history.replaceState({ ...history.state, fromDashboard: !!adminTable, userList }, '')
  }
  function returnToUsers() {
    const users = history.state?.userList
    const row = route.page === 'admin' && route.admin?.user
    browseAdmin(users ?? { section: 'users', query: '', page: 0 })
    if (users && row) history.replaceState({ ...history.state, adminRow: row }, '')
  }
  function returnToAdmin() {
    if (route.page !== 'admin') return
    if (history.state?.fromDashboard) history.back()
    else navigate({ page: 'admin', admin: route.admin }, true)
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
    // The lobby may still be loading when returning from the workshop.
    // Preserve the current URL's visibility and default new invites to private.
    const privateRoom = conn.lobby.rooms.find(r => r.id === id)?.private ??
      ('room' in route && route.room === id ? !!route.privateRoom : true)
    navigate({ page, room: id, privateRoom })
  }
  function watch(match: string, fromBriefing = false) {
    navigate({ page: 'table', match, fromBriefing }, !!('room' in route && route.room))
  }
  // Only the navigation that dealt the match plays the opening sequence.
  function enterMatch(match: string, fromBriefing = false, puzzles?: PuzzleVisit) {
    navigate({ page: 'table', match, fromBriefing, fresh: true, puzzles }, !!('room' in route && route.room))
  }
  function browseArchive(archive: ArchivePosition, previous?: ArchivePosition) {
    if (previous) history.replaceState({ archive: previous }, '')
    navigate({ page: 'archive', archive }, !previous && route.page === 'archive')
  }
  function historyMatch(match: string, target: 'board' | 'replay', archive: ArchivePosition) {
    history.replaceState({ archive }, '')
    navigate({ page: 'table', match, fromBriefing: false, fromHistory: true, archive,
      replay: target === 'replay' ? { move: 0 } : undefined })
  }
  function profileMatch(match: string, replay: boolean) {
    navigate({ page: 'table', match, fromBriefing: false, fromProfile: true, replay: replay ? { move: 0 } : undefined })
  }
  function review(replay?: ReplayStart, replace = false) {
    if (route.page === 'table' && !route.viewing && route === current.current)
      navigate({ ...route, replay, fresh: false }, replace)
  }
  async function historyFile(input: File, archive: ArchivePosition) {
    const file = await importReplay(input)
    // A local recording never leaves memory. Refresh returns to its archive.
    if (current.current === route) navigate({ page: 'file', file, archive })
  }
  function spectate(target: WatchTarget) {
    const replace = route.page === 'table' && route.match === target.match || !!('room' in route && route.room)
    navigate(spectatorRoute(target), replace)
  }
  async function deal(start: () => Promise<string>, fromBriefing = false, puzzles?: PuzzleVisit) {
    if (starting.current) return
    starting.current = true
    try {
      const match = await start()
      if (current.current === route) {
        if (puzzles && route.page === 'puzzles') history.replaceState({ puzzles }, '')
        enterMatch(match, fromBriefing, puzzles)
      }
    } finally {
      starting.current = false
    }
  }
  function solo(setup: Solo, fromBriefing = false) {
    return deal(() => rpc<string>('solo', { ...setup, cardBack, cardAnimations }), fromBriefing)
  }
  function playPuzzle(puzzle: string, visit?: PuzzleVisit, puzzleKey?: string) {
    return deal(() => rpc<string>('solo', { puzzle, puzzleKey, cardBack, cardAnimations }), false, visit)
  }
  function soloRematch(b: Brief) {
    return deal(() => boardCommand<string>(b, 'rematch', { cardBack, cardAnimations }))
  }
  function startLesson({ key, side }: Exercise) {
    const active = pendingLesson(games, key)
    const fromBriefing = route.page === 'camp' || (route.page === 'table' && route.fromBriefing)
    if (active) watch(active.id, fromBriefing)
    else solo({ runId: 'lessons', lesson: key, side, level: 0 }, fromBriefing)
  }

  const seat = route.page === 'table' && !route.viewing ? route.match : undefined
  // A retained board can mount the result and log immediately. Enqueue
  // the fresh board before their passive effects on this ordered socket.
  useLayoutEffect(() => {
    if (!seat || !conn.online) return
    let active = true
    signIn(undefined)
    conn.watch(seat).catch((e) => {
      if (!active) return
      // A guest can own a solo game. Try that seat first, then preserve
      // the bookmark for signing in on another browser.
      if (!conn.user && !Object.hasOwn(conn.snaps, seat) && e.message.startsWith('Table unavailable')) return signIn(seat)
      go(route.fromProfile ? 'profile' : route.page === 'table' && route.fromHistory ? 'archive' : 'home', true)
      if (e.message === matchErrors.expired || e.message === 'Table unavailable') conn.showMatchIssue(e.message)
      else conn.report(e.message)
    })
    return () => { active = false }
  }, [seat, conn.online, conn.user])

  const following = conn.user && route.page === 'table' && route.viewing ? route.match : undefined
  const viewing = route.page === 'table' ? route.viewing : undefined
  useEffect(() => {
    if (!following || !viewing || !conn.online) return
    let active = true
    conn.spectate({ match: following, ...viewing }).catch(e => {
      if (!active) return
      conn.report(e.message)
      go('lobby', true)
    })
    return () => { active = false }
  }, [following, viewing, conn.online, conn.user])
  useEffect(() => {
    if (following) return () => conn.unfollow(following)
  }, [following])
  useEffect(() => {
    if (following && following === conn.closed) {
      conn.report('Viewing has closed for this watch link.')
      go('lobby', true)
    }
  }, [following, conn.closed])

  return { route, privateMatch, popup, open, games, go, browseAchievements, leaveAchievements, browseAdmin, returnToAdmin, returnToUsers, debrief, planWith, planAs, room, watch, enterMatch, review, browseArchive, historyGames: conn.lobby.games, historyPage, historyMatch, profileMatch, historyFile, spectate, solo, playPuzzle, browsePuzzles, soloRematch, startLesson }
}

export type Navigation = ReturnType<typeof useNavigation>

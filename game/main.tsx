import { PrintChoices } from './ui/cards/PrintPicker.tsx'
import { LanguageProvider, useLanguage } from './ui/i18n/language.tsx'
import { createRoot } from 'react-dom/client'
import { useEffect, useMemo, useState } from 'react'
import { MotionPreferences, useMotionPreferences } from './ui/motionPreferences.tsx'
import { OpponentHandProvider } from './ui/opponentHandPreference.tsx'
import { ActionHandProvider } from './ui/actionHand.tsx'
import { artworkFor, ArtworkContext } from './ui/cards/artwork.ts'
import { grantStyles } from './cardStyles.ts'
import { pastOverdrive } from './heist/overdrive.ts'
import { library } from './lists.ts'
import { CardPreview } from './ui/cards/cardPreview.tsx'
import { ChatEvents } from './ui/ChatLog.tsx'
import { useConnection } from './ui/client.ts'
import { reportBrowserError, reportReactError } from './ui/browserErrors.ts'
import { useAudioSettings } from './ui/audio.ts'
import { Accounts } from './ui/account.tsx'
import { useProfile, type SessionControl } from './ui/profile.ts'
import { RuleChoices } from './ui/useRuleChoices.ts'
import { DeckOrganization, useRecentDeck } from './ui/useDeckOrganization.ts'
import { Practice } from './ui/skirmish.tsx'
import type { PracticeWorkshop } from './ui/practiceRules.ts'
import { chosenFormat } from './ruleChoice.ts'
import { RoomJoinNotice } from './ui/lobby/RoomJoinNotice.tsx'
import { useHostActivity } from './ui/lobby/useHostActivity.ts'
import { usePuzzleCatalog } from './ui/puzzleCatalog.ts'
import { HeistHome, HeistScreen, pendingHeist } from './ui/heist.tsx'
import { Home } from './ui/Home.tsx'
import { Opening } from './ui/entryPages.ts'
import type { HomeMode } from './ui/homeActivity.ts'
import { destinations, useNavigation } from './ui/navigation.ts'
import { Frame, SignInPrompt, type SessionFrame } from './ui/Frame.tsx'
import { BrowserUpdates } from './ui/ReleaseNotes.tsx'
import { MatchScreen, WatchScreen } from './ui/MatchScreen.tsx'
import { LoadingBar, OpeningGame } from './ui/LoadingBar.ts'
import { Mark } from './ui/Brand.tsx'
import './ui/style.css'

function App({ account }: { account: SessionControl }) {
  const conn = useConnection(account)
  const language = useLanguage()
  const profile = useProfile(account, conn, language)
  const nav = useNavigation(conn, profile)
  useHostActivity(conn)
  const { cardStyles, heist, printings, setPrintings } = profile
  const choices = useMemo(() => ({ printings, setPrintings }), [printings, setPrintings])
  const { animateArt } = useMotionPreferences()
  const { locale } = language
  const stock = useMemo(() => artworkFor(cardStyles.equipped, animateArt, locale), [cardStyles.equipped, animateArt, locale])
  const artwork = useMemo(() => stock.withPrintings(printings), [stock, printings])
  useEffect(() => {
    if (!heist.attempts) return
    const next = grantStyles(cardStyles, pastOverdrive(nav.games, heist.attempts))
    if (next !== cardStyles) profile.setCardStyles(next)
  }, [nav.games, heist.attempts, cardStyles])
  // Keep the public introduction and guides reachable until Home is ready.
  if (language.loading) return nav.route.page === 'home'
    ? <Opening t={language.t} loading />
    : <OpeningGame t={language.t} />
  return <PrintChoices.Provider value={choices}><ArtworkContext.Provider value={artwork}>
    <CardPreview />
    {conn.user && <RoomJoinNotice conn={conn} nav={nav} />}
    <ChatEvents.Provider value={conn.chatEvents}>
      <BrowserUpdates info={conn.release} online={conn.online} route={nav.route}>
        <RuleChoices.Provider value={profile.ruleChoices}>
          <DeckOrganization.Provider value={profile.deckOrganization}>
            <Screen account={account} conn={conn} profile={profile} nav={nav} />
          </DeckOrganization.Provider>
        </RuleChoices.Provider>
      </BrowserUpdates>
    </ChatEvents.Provider>
  </ArtworkContext.Provider></PrintChoices.Provider>
}

function Screen({ account, conn, profile, nav }: Pick<SessionFrame, 'account' | 'conn' | 'profile' | 'nav'>) {
  const { t } = useLanguage()
  const { route, go, watch, solo, games } = nav
  const snap = route.page !== 'table' ? undefined : !route.viewing ? (Object.hasOwn(conn.snaps, route.match) ? conn.snaps[route.match] : undefined)
    : conn.observed?.brief.id === route.match &&
      (conn.observed.perspective === 'public' ||
        (route.viewing.perspective !== 'public' && (route.viewing.fullKey || conn.observed.publicFullInfo)))
      ? conn.observed : undefined
  const audio = useAudioSettings(route.page, snap)
  const puzzleId = snap?.brief.puzzle
  const needCatalog = (route.page === 'puzzles' && !route.puzzlePage) || (!!puzzleId && !snap?.spectator)
  const catalog = usePuzzleCatalog(conn.online && needCatalog, puzzleId)
  // Keep the chosen spotlight across Back and Forward. A new session
  // still opens on the player's favorite or most recent activity.
  const [spotlight, selectMode] = useState<HomeMode>()
  const [deck, pick] = useState('')
  const all = useMemo(() => ({ ...library, ...profile.custom }), [profile.custom])
  const rememberDeck = useRecentDeck()
  const [practice, resume] = useState<PracticeWorkshop>()
  // Each return is consumed once. Neither a workshop test nor a Skirmish
  // seat belongs to later visits to the standalone workshop.
  const personalWorkshop = route.page === 'deck' && !route.room
  useEffect(() => {
    if (route.page !== 'practice') pick('')
    if (!personalWorkshop) resume(undefined)
  }, [route.page, personalWorkshop])
  const [reviewed, markReviewed] = useState('')
  const frame = { account, conn, profile, nav, audio }

  const needsPages = !['table', 'home', 'practice', 'safehouse', 'heist'].includes(route.page)
  const [pages, setPages] = useState<typeof import('./ui/pages.ts')>()
  const [failed, fail] = useState(false)
  useEffect(() => {
    if (!needsPages || pages || failed) return
    let current = true
    import('./ui/pages.ts').then(p => { if (current) setPages(p) }, () => { if (current) fail(true) })
    return () => { current = false }
  }, [needsPages, pages, failed])
  if (needsPages && !pages) return failed ? <main className="checkingAccount" role="status"><Mark />
    <button onClick={() => fail(false)}>{t('Try again')}</button>
    <button onClick={() => location.reload()}>{t('Refresh game')}</button>
  </main> : <OpeningGame t={t} />

  if (!conn.user) {
    const reason = route.page === 'table' && route.viewing ? 'spectator'
      : route.page === 'table' && nav.privateMatch === route.match && !snap ? 'match'
      : 'room' in route && route.room ? 'invite'
      : route.page === 'lobby' ? 'multiplayer' : undefined
    if (reason) return <Frame {...frame} title={route.page === 'table' ? t(reason === 'match' ? 'Private match' : destinations.lobby) : destinations.lobby}>
      <main className="onlineGate"><SignInPrompt account={account} reason={reason} /></main>
    </Frame>
  }

  // A match owns its review and table controls. Changing matches or leaving
  // the table drops any pending replay, selection and playback timer together.
  if (route.page === 'profile') return pages && <pages.PlayerCardScreen key={route.playerKey ?? 'my profile'} frame={frame} playerKey={route.playerKey} />
  if (route.page === 'admin') return pages && <pages.AdminScreen frame={frame} filter={route.admin} table={route.adminTable} />
  if (route.page === 'shared') return pages && <pages.SharedReplayScreen key={route.match + ':' + route.key + ':' + (route.legacy ? 'move' : 'step') + route.move}
    frame={frame} match={route.match} accessKey={route.key} />
  if (route.page === 'file') return pages && <pages.ReplayFileScreen frame={frame} file={route.file} />
  if (needCatalog && (!catalog.puzzles?.length || (puzzleId && !catalog.puzzles.some(p => p.id === puzzleId)))) {
    return <Frame {...frame} title={t('Puzzles')} back={puzzleId ? () => go('puzzles') : undefined}>
      <main className="onlineGate" role="status">
        {conn.online && catalog.failed ? <>
          <p>{t('Couldn’t load the puzzle library.')}</p>
          <button onClick={catalog.retry}>{t('Try again')}</button>
        </> : <div className="loadingGate"><LoadingBar />{t(conn.online ? 'Loading…' : 'Reconnecting to the game…')}</div>}
      </main>
    </Frame>
  }
  if (route.page === 'table') {
    const { match } = route
    if (!snap) return <Frame {...frame} title={t('Restoring table')} back={route.fromProfile ? () => go('profile') : route.fromHistory ? () => go('archive') : undefined}>
      <main className="onlineGate" role="status">
        <div className="loadingGate"><LoadingBar />{t(conn.online ? 'Restoring the table…' : 'Reconnecting to the game…')}</div>
      </main>
    </Frame>
    if (snap.spectator) return <WatchScreen key={match} frame={frame} snap={snap} />
    const result = match + ':' + snap.brief.branch
    return (
      <MatchScreen
        key={match}
        frame={frame}
        snap={snap}
        puzzles={catalog.puzzles}
        reviewed={reviewed === result}
        markReviewed={() => markReviewed(result)}
      />
    )
  }

  if (route.page === 'puzzles') return pages && <pages.PuzzlePages frame={frame} page={route.puzzlePage} official={catalog.puzzles} />
  const { put, save, update } = profile
  const { voiceLevel } = audio
  const { page, room } = route
  const play = (k: string) => { rememberDeck(k); pick(k); go('practice') }
  const returnPractice = () => go('practice', true)
  const heist = pendingHeist(games, profile.heist)
  const title = page === 'home' ? 'São Paulo' : page === 'camp' ? 'Second Shift' : destinations[page]
  return (
    <Frame {...frame} title={title}
      back={page === 'heist' ? () => go('safehouse') : room ? page === 'deck' ? () => nav.room(room) : () => go('lobby')
        : personalWorkshop && practice ? returnPractice : undefined}>
      {page === 'home' && <Home frame={frame} heist={heist} selected={spotlight} selectMode={selectMode} />}
      {pages && page === 'camp' && <pages.Campaign startLesson={nav.startLesson} online={conn.online}
        {...{ save, update, all, solo, games, go, watch, voiceLevel }} />}
      {page === 'practice' && <Practice all={all} initial={deck} solo={solo} online={conn.online} neural={conn.neural}
        resume={practice} workshop={setup => { resume(setup); go('deck') }} />}
      {page === 'safehouse' && <HeistHome match={heist} frame={frame} />}
      {page === 'heist' && <HeistScreen key={heist?.id ?? profile.heist.attempts} match={heist} frame={frame} />}
      {pages && page === 'lobby' && <pages.Lobby {...{ conn, all, nav, profile }} target={room} autoShareReplay={profile.autoShareReplay} />}
      {pages && page === 'deck' && (room
        ? <pages.RoomWorkshop key={room} id={room} conn={conn} back={() => nav.room(room)} {...{ all, put, play }} />
        : <pages.Editor {...{ all, put, play }} room={practice && {
          id: 'skirmish', skirmish: true, format: chosenFormat(practice.choice), side: practice.seat,
          choose: async (_, key) => {
            const player = practice.seat === practice.side
            if (player) rememberDeck(key)
            resume({ ...practice, [player ? 'key' : 'enemy']: key })
          },
          back: returnPractice,
        }} />)}
      {pages && page === 'archive' && <pages.MatchHistory guest={!conn.user} nav={nav} online={conn.online} onImport={nav.historyFile} />}
    </Frame>
  )
}

window.addEventListener('error', e => reportBrowserError(e.error, 'error'))
window.addEventListener('unhandledrejection', e => reportBrowserError(e.reason, 'rejection'))

// Fetch CSS alongside JS without blocking the HTML loading indicator.
// Change the sheet's media list without refetching the link, then mount.
const styles = document.querySelector<HTMLLinkElement>('link[rel=stylesheet][media=print]')
function start() {
  // Chromium can expose an empty sheet even when its request failed.
  if (document.documentElement.classList.contains('openingFailed')) return
  if (styles?.sheet) styles.sheet.media.mediaText = 'all'

  // Prepare the tiny credit glyph while connecting. The first screen with
  // prices would otherwise lay out with a system fallback and then again.
  void document.fonts.load('1em credit', '₡').catch(() => {})

  createRoot(document.querySelector('#root')!, {
    onUncaughtError: reportReactError, onRecoverableError: reportReactError,
  }).render(
    <LanguageProvider>
      <MotionPreferences>
        <OpponentHandProvider>
          <ActionHandProvider>
            <Accounts>{(account) => <App account={account} />}</Accounts>
          </ActionHandProvider>
        </OpponentHandProvider>
      </MotionPreferences>
    </LanguageProvider>,
  )
}
if (!styles || styles.sheet) start()
else styles.addEventListener('load', start, { once: true })

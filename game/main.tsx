import { createRoot } from 'react-dom/client'
import { useEffect, useMemo, useState } from 'react'
import { useStillArt } from './ui/art/useStillArt.ts'
import { artworkFor, ArtworkContext } from './ui/cards/artwork.ts'
import { grantStyles } from './cardStyles.ts'
import { pastOverdrive } from './heist/overdrive.ts'
import { library } from './lists.ts'
import { CardPreview } from './ui/cards/cardPreview.tsx'
import { useConnection } from './ui/client.ts'
import { stored } from './ui/storage.ts'
import { useAudioSettings } from './ui/audio.ts'
import { Accounts } from './ui/account.tsx'
import { syncStatus } from './ui/account/player.tsx'
import { useProfile, type SessionControl } from './ui/profile.ts'
import { Campaign } from './ui/campaign/campaign.tsx'
import { Editor } from './ui/decks.tsx'
import { Practice } from './ui/skirmish.tsx'
import { Lobby } from './ui/lobby.tsx'
import { PuzzleLibrary } from './ui/puzzles.tsx'
import { HeistHome, HeistScreen, pendingHeist } from './ui/heist.tsx'
import { Home } from './ui/Home.tsx'
import { destinations, useNavigation } from './ui/navigation.ts'
import { Frame, SignInPrompt, type SessionFrame } from './ui/Frame.tsx'
import { ReplayFileScreen } from './ui/ReplayFileScreen.tsx'
import { MatchHistory } from './ui/MatchHistory.tsx'
import { MatchScreen, WatchScreen } from './ui/MatchScreen.tsx'
import './ui/style.css'

function App({ account }: { account: SessionControl }) {
  const conn = useConnection(account)
  const profile = useProfile(account, conn)
  const nav = useNavigation(conn, profile.cardBack)
  const { cardStyles, heist } = profile
  const still = useStillArt()
  const artwork = useMemo(() => artworkFor(cardStyles.equipped, !still), [cardStyles.equipped, still])
  useEffect(() => {
    if (!heist.attempts) return
    const next = grantStyles(cardStyles, pastOverdrive(nav.games, heist.attempts))
    if (next !== cardStyles) profile.setCardStyles(next)
  }, [nav.games, heist.attempts, cardStyles])
  return <ArtworkContext.Provider value={artwork}>
    <CardPreview />
    <Screen account={account} conn={conn} profile={profile} nav={nav} />
  </ArtworkContext.Provider>
}

function Screen({ account, conn, profile, nav }: Pick<SessionFrame, 'account' | 'conn' | 'profile' | 'nav'>) {
  const { route, go, watch, solo, games } = nav
  const snap = route.page !== 'table' ? undefined : !route.viewing ? conn.snaps[route.match]
    : conn.observed?.brief.id === route.match && (route.viewing.fullKey || conn.observed.perspective === 'public')
      ? conn.observed : undefined
  const audio = useAudioSettings(route.page, snap)
  const [expert, setExpert] = useState(false)
  const [deck, pick] = useState('')
  const [reviewed, markReviewed] = useState('')
  const backs = {
    current: profile.cardBack, select: profile.setCardBack,
    status: account.session.user ? 'Account · ' + syncStatus(profile, conn.online) : 'Guest · This browser only',
  }
  const frame = { account, conn, profile, nav, audio, backs }

  if (!conn.user) {
    const reason = route.page === 'table' && route.viewing ? 'spectator'
      : 'room' in route && route.room ? 'invite'
      : route.page === 'lobby' ? 'multiplayer' : undefined
    if (reason) return <Frame {...frame} title={destinations.lobby}>
      <main className="onlineGate"><SignInPrompt account={account} reason={reason} /></main>
    </Frame>
  }

  // A match owns its review and table controls. Changing matches or leaving
  // the table drops any pending replay, selection and playback timer together.
  if (route.page === 'file') return <ReplayFileScreen frame={frame} file={route.file} />
  if (route.page === 'table') {
    const { match } = route
    if (!snap) return <Frame {...frame} title="Restoring table" />
    if (snap.spectator) return <WatchScreen key={match} frame={frame} snap={snap} />
    const result = match + ':' + snap.brief.branch
    return (
      <MatchScreen
        key={match}
        frame={frame}
        snap={snap}
        reviewed={reviewed === result}
        markReviewed={() => markReviewed(result)}
      />
    )
  }

  const { custom, put, save, update } = profile
  const { voiceLevel } = audio
  const { page, room } = route
  const all = { ...library, ...custom }
  const heist = pendingHeist(games, profile.heist)
  const title = page === 'home' ? 'São Paulo' : page === 'camp' ? 'Second Shift' : destinations[page]
  return (
    <Frame {...frame} title={title}
      back={page === 'heist' ? () => go('safehouse') : room ? page === 'deck' ? () => nav.room(room) : () => go('lobby') : undefined}>
      {page === 'home' && <Home frame={frame} heist={heist} />}
      {page === 'camp' && <Campaign startLesson={nav.startLesson} online={conn.online}
        {...{ save, update, all, solo, games, go, watch, voiceLevel }} />}
      {page === 'practice' && <Practice all={all} initial={deck} solo={solo} />}
      {page === 'safehouse' && <HeistHome match={heist} frame={frame} />}
      {page === 'heist' && <HeistScreen key={heist?.id ?? profile.heist.attempts} match={heist} frame={frame} />}
      {page === 'puzzles' && <PuzzleLibrary {...{ expert, setExpert }} games={conn.lobby.games} play={p => solo({ puzzle: p.id })} offline={!conn.online} />}
      {page === 'lobby' && <Lobby {...{ conn, all, nav, backs }} target={room} />}
      {page === 'deck' && (
        <Editor
          room={room ? conn.lobby.rooms.find(r => r.id === room) : undefined}
          all={all}
          put={put}
          play={(k) => {
            pick(k)
            go('practice')
          }}
        />
      )}
      {page === 'archive' && <MatchHistory guest={!conn.user} nav={nav} online={conn.online} onImport={nav.historyFile} />}
    </Frame>
  )
}

document.documentElement.classList.toggle(
  'still',
  stored('reduced', matchMedia('(prefers-reduced-motion: reduce)').matches),
)
createRoot(document.querySelector('#root')!).render(
  <Accounts>{(account) => <App account={account} />}</Accounts>,
)

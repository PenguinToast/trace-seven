import { createRoot } from 'react-dom/client'
import { useState } from 'react'
import { library } from './lists.ts'
import { retiredChapter } from './protocol.ts'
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
import { HeistScreen, pendingHeist } from './ui/heist.tsx'
import { Glyph, Icon } from './ui/icons.tsx'
import { two } from './ui/shared.tsx'
import { destinations, matchTitle, useNavigation } from './ui/navigation.ts'
import { Frame, SignInPrompt } from './ui/Frame.tsx'
import { ReplayFileScreen } from './ui/ReplayFileScreen.tsx'
import { MatchHistory } from './ui/MatchHistory.tsx'
import { MatchScreen, WatchScreen } from './ui/MatchScreen.tsx'
import './ui/style.css'

function App({ account }: { account: SessionControl }) {
  const conn = useConnection(account)
  const profile = useProfile(account, conn)
  const nav = useNavigation(conn, profile.cardBack)
  const { route, go, watch, open, solo, games } = nav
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
  const ongoing = games.find((g) => !g.winner && !retiredChapter(g))
  const heist = pendingHeist(games, profile.heist)
  const title = page === 'home' ? 'São Paulo' : page === 'camp' ? 'Second Shift' : destinations[page]
  return (
    <Frame {...frame} title={title}
      back={room ? page === 'deck' ? () => nav.room(room) : () => go('lobby') : undefined}>
      {page === 'home' && (
        <main className="home">
          <div className="lead">
            <h1>
              SECOND
              <br />
              <em>SHIFT</em>
            </h1>
            <p>
              The voice that saved your partner sounds exactly like yours.
              <br />
              You weren’t on the call.
            </p>
            <button className="primary" onClick={() => go('camp')}>
              {save.phase === 'end'
                ? 'Campaign journal'
                : save.number === 1 && !save.line && save.phase === 'opening'
                ? 'Begin campaign'
                : 'Continue · ' + two(save.number)}{' '}
              <Icon name="arrow" />
            </button>
            <button className="learnLink" onClick={() => open('learn')}>
              {!games.some(g => g.winner === g.side) && <small>New? Start here</small>}
              Learn to play
            </button>
            {ongoing && (
              <button className="bare resume" onClick={() => watch(ongoing.id)}>
                <Icon name="play" /> <span>Resume {matchTitle(ongoing)}</span>
              </button>
            )}
            {account.session.user === null && (
              <small className="guestProgress">Guest games expire 30 days after your last move.
                {account.session.registration !== false && (account.session.googleLogin || account.session.emailVerification ||
                  account.session.verifiedEmail || account.session.emailSignupOrigin) && ' Create an account here to keep your progress.'}</small>
            )}
          </div>
          <footer>
            {(Object.keys(destinations) as (keyof typeof destinations)[]).map(k => (
              <button key={k} onClick={() => go(k)} title={k === 'lobby' && !conn.user ? 'Sign in to play online' : undefined}>
                <Icon name={k} />
                {k === 'heist' && heist ? 'Continue heist' : destinations[k]}
                <span><Glyph name={k === 'lobby' && !conn.user ? 'lock' : 'launch'} /></span>
              </button>
            ))}
          </footer>
        </main>
      )}
      {page === 'camp' && <Campaign startLesson={nav.startLesson} online={conn.online}
        {...{ save, update, all, solo, games, go, watch, voiceLevel }} />}
      {page === 'practice' && <Practice all={all} initial={deck} solo={solo} />}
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
  <>
    <CardPreview />
    <Accounts>{(account) => <App account={account} />}</Accounts>
  </>,
)

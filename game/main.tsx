import { createRoot } from 'react-dom/client'
import { useState } from 'react'
import { library } from './lists.ts'
import { retiredChapter } from './protocol.ts'
import { CardPreview } from './ui/cards/cardPreview.tsx'
import { useConnection } from './ui/client.ts'
import { stored } from './ui/storage.ts'
import { useAudioSettings } from './ui/audio.ts'
import { Accounts } from './ui/account.tsx'
import { useProfile, type SessionControl } from './ui/profile.ts'
import { Campaign } from './ui/campaign/campaign.tsx'
import { Editor } from './ui/decks.tsx'
import { Practice } from './ui/skirmish.tsx'
import { Lobby } from './ui/lobby.tsx'
import { PuzzleLibrary } from './ui/puzzles.tsx'
import { Glyph, Icon } from './ui/icons.tsx'
import { two } from './ui/shared.tsx'
import { destinations, matchTitle, useNavigation } from './ui/navigation.ts'
import { Frame } from './ui/Frame.tsx'
import { MatchScreen, WatchScreen } from './ui/MatchScreen.tsx'
import './ui/style.css'

function App({ account }: { account: SessionControl }) {
  const conn = useConnection(account.check)
  const profile = useProfile(account, conn)
  const nav = useNavigation(conn)
  const { route, go, watch, open, solo, games } = nav
  const snap = route.page !== 'table' ? undefined : !route.viewing ? conn.snaps[route.match]
    : conn.observed?.brief.id === route.match && (route.viewing.fullKey || conn.observed.perspective === 'public')
      ? conn.observed : undefined
  const audio = useAudioSettings(route.page, snap)
  const [expert, setExpert] = useState(false)
  const [deck, pick] = useState('')
  const [reviewed, markReviewed] = useState('')
  const frame = { account, conn, profile, nav, audio }

  // A match owns its review and table controls. Changing matches or leaving
  // the table drops any pending replay, selection and playback timer together.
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
                <Icon name="play" /> Resume {matchTitle(ongoing)}
              </button>
            )}
          </div>
          <footer>
            {(Object.keys(destinations) as (keyof typeof destinations)[]).map(k => (
              <button key={k} onClick={() => go(k)}>
                <Icon name={k} />
                {destinations[k]}
                <span><Glyph name="launch" /></span>
              </button>
            ))}
          </footer>
        </main>
      )}
      {page === 'camp' && <Campaign startLesson={nav.startLesson} {...{ save, update, all, solo, games, go, watch, voiceLevel }} />}
      {page === 'practice' && <Practice all={all} initial={deck} solo={solo} />}
      {page === 'puzzles' && <PuzzleLibrary {...{ expert, setExpert }} games={conn.lobby.games} play={p => solo({ puzzle: p.id })} offline={!conn.online} />}
      {page === 'lobby' && <Lobby {...{ conn, all, nav }} target={room} />}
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
      {page === 'archive' && (
        <section className="narrow sheet">
          <small>Saved on this server</small>
          <h1>Match history</h1>
          {!games.length && <p>No matches yet.</p>}
          <div className="list">
            {games.map((g) => (
              <button key={g.id} onClick={() => watch(g.id)}>
                <Icon name={g.side} />
                {matchTitle(g)}
                <small>
                  {new Date(g.at).toLocaleDateString()} ·{' '}
                  {!g.winner ? 'Resume' : g.side === g.winner ? 'Victory' : 'Defeat'}
                </small>
              </button>
            ))}
          </div>
        </section>
      )}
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

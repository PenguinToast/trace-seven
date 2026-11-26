import { createRoot } from 'react-dom/client'
import { CardPreview } from './ui/cards/cardPreview.tsx'
import { useEffect, useState, useRef, useMemo } from 'react'
import { tab, rpc, stored, useConnection, useStored, volume } from './ui/client.ts'
import { library } from './lists.ts'
import { Campaign, Voice, finishChapter } from './ui/campaign/campaign.tsx'
import { Replays } from './ui/campaign/speech.tsx'
import { Accounts, AccountButton, useProfile, type SessionControl } from './ui/account.tsx'
import { Learn, nextLesson } from './ui/campaign/learning.tsx'
import { milestone } from './ui/campaign/mission.tsx'
import { newEvents } from './logEvents.ts'
import { Ending } from './ui/table/ending.tsx'
import { getChapter } from './story/index.ts'
import { Editor, Practice } from './ui/decks.tsx'
import { Lobby } from './ui/lobby.tsx'
import { findPuzzle } from './puzzles/index.ts'
import { PuzzleLibrary, nextPuzzle } from './ui/puzzles.tsx'
import { Table, Guide } from './ui/table/Table.tsx'
import { BoardJumps } from './ui/table/BoardJumps.tsx'
import { Modal, Icon, Mark, Settings, two } from './ui/shared.tsx'
import type { View } from './types.ts'
import { campaignId, retiredChapter, rival, type Brief } from './protocol.ts'
import './ui/style.css'

const destinations = {
  practice: 'Skirmish',
  puzzles: 'Puzzles',
  lobby: 'Multiplayer',
  deck: 'Deck workshop',
  archive: 'Match history',
}
type Tape = { decisions: string[]; version: string; views: View[]; perspective: string; branch: number }
function reviewLabel(tape: Tape, index: number) {
  const label = tape.decisions[index]
  if (!index || (label !== 'corp decision' && label !== 'runner decision')) return label
  // A private decision may still have visible consequences. The log is a
  // rolling window. Only show an entry added by this step, in this seat's view.
  const events = newEvents(tape.views[index - 1], tape.views[index])
  return events.findLast((entry) => !/^(corp|runner) wins ·/i.test(entry)) || label
}
function matchTitle(b: Brief) {
  if (retiredChapter(b)) return 'The Last Address · ' + b.title
  return b.chapter ? getChapter(b.chapter, b.storyFlags).title : b.title
}
function App({ account }: { account: SessionControl }) {
  const conn = useConnection(account.check)
  const profile = useProfile(account, conn)
  const { custom, put, save, update } = profile
  const [page, go] = useState(location.search || location.hash.startsWith('#invite=') ? 'lobby' : tab.get('page') || 'home')
  const [match, m] = useState(tab.get('match') || '')
  const [expert, setExpert] = useState(false)
  const [deck, pick] = useState('')
  const [popup, open] = useState('')
  const [muted, mute] = useStored('muted', false)
  const [voices, setVoices] = useStored('voices', 0.85)
  const voiceLevel = muted ? 0 : voices
  const [tape, load] = useState<Tape>(),
    [index, seek] = useState(0),
    [speed, tick] = useState(0)
  const [finalBoard, showFinalBoard] = useState(false)
  const [reviewed, markReviewed] = useState('')
  const replayRequest = useRef(0)
  const starting = useRef(false)
  const snap = conn.snaps[match],
    b = snap?.brief
  const isStory =
    b?.campaign === campaignId && b.runId === save.id && b.chapter === save.number && save.phase === 'brief'
  const chapter = useMemo(
    () =>
      b?.chapter && !retiredChapter(b)
        ? { ...getChapter(b.chapter, b.storyFlags, snap.view.reason), fullGame: b.fullGame }
        : undefined,
    [b?.id, b?.chapter, b?.campaign, snap?.view.reason],
  )
  const outcome = b?.mission && chapter && (b.side === b.winner ? chapter.winLine : chapter.lossLine)
  const shown = tape ? tape.views[index] : snap?.view
  const recorded = tape && (b?.puzzle && !index ? 'Starting position' : reviewLabel(tape, index))
  const all = { ...library, ...custom }
  const games = conn.lobby.games.filter(g => !g.puzzle).sort((a, b) => b.at - a.at)
  const puzzle = b?.puzzle ? findPuzzle(b.puzzle) : undefined
  const following = puzzle && nextPuzzle(puzzle.id, conn.lobby.games)
  const ongoing = games.find((g) => !g.winner && !retiredChapter(g))
  const room = conn.lobby.rooms.find((r) => r.id === b?.room)
  const rivalSeat = room?.seats[rival(b!.side)]
  const inTable = page === 'table'
  const closeReview = () => {
    replayRequest.current++
    load(undefined)
    showFinalBoard(false)
    tick(0)
  }
  const watch = (id: string) => {
    open('')
    window.scrollTo(0, 0)
    closeReview()
    m(id)
    go('table')
  }
  const solo = async (p: any) => {
    if (starting.current) return
    starting.current = true
    try {
      watch(await rpc('solo', p))
    } finally {
      starting.current = false
    }
  }
  const replay = async (perspective: string, previous = false) => {
    const request = ++replayRequest.current
    tick(0)
    const t = await rpc<Tape>('replay', { match, perspective })
    if (request !== replayRequest.current) return
    if (!tape) seek(previous ? Math.max(0, t.views.length - 2) : 0)
    markReviewed(match)
    load(t)
  }
  const step = (i: number) => {
    tick(0)
    seek(i)
  }
  const back = () => {
    closeReview()
    if (!inTable || !(tape || finalBoard)) {
      go(inTable && puzzle ? 'puzzles' : inTable && isStory ? 'camp' : 'home')
      if (inTable && b?.runId === 'lessons') open('learn')
    }
  }
  useEffect(() => volume(), [muted])
  useEffect(() => {
    tab.set('page', page)
    tab.set('match', match)
    if (inTable && match && conn.online)
      conn.watch(match).catch((e) => {
        conn.report(e.message)
        go('home')
      })
  }, [match, page, conn.online])
  useEffect(() => {
    if (!speed || !tape) return
    if (index >= tape.views.length - 1) {
      tick(0)
      return
    }
    const t = setTimeout(() => {
      if (document.querySelector('dialog[open]')) tick(0)
      else seek(index + 1)
    }, 1150 / speed)
    return () => clearTimeout(t)
  }, [tape, index, speed])
  const win = b?.winner === b?.side
  const next = b?.runId === 'lessons' && b.winner ? nextLesson(b) : undefined
  const startLesson = (side: 'corp' | 'runner', chapter?: number) => {
    const active = games.find(
      (g) =>
        !retiredChapter(g) && g.runId === 'lessons' && !g.winner && g.chapter === chapter && g.side === side,
    )
    if (active) watch(active.id)
    else solo({ runId: 'lessons', side, chapter, guided: true, level: 0 })
  }
  return (
    <div className={'screen ' + page + 'Page'}>
      <div className="rain" />
      <nav>
        {page !== 'home' && (
          <button className="bare" aria-label="Back" onClick={back}>
            <Icon name="back" />
          </button>
        )}
        <button
          className="brand bare"
          onClick={() => {
            go('home')
            closeReview()
          }}
        >
          <Mark />
          NETRUNNER
        </button>
        <small className="context">
          {page === 'home'
            ? 'São Paulo'
            : page === 'camp'
            ? 'Second Shift'
            : inTable
            ? (b?.chapter ? two(b.chapter) + '　/　' : '') +
              (chapter?.title || (b ? matchTitle(b) : 'Restoring table'))
            : destinations[page as keyof typeof destinations]}
        </small>
        {inTable && shown && <BoardJumps side={shown.side} />}
        <span className="grow" />
        <small
          className={'signal ' + (!conn.online || (rivalSeat && !rivalSeat.online && inTable) ? 'off' : '')}
        >
          {!conn.online
            ? 'Reconnecting'
            : rivalSeat && !rivalSeat.online && inTable
            ? 'Opponent offline'
            : 'Connected'}
        </small>
        <AccountButton account={account} profile={profile} online={conn.online} />
        <button className="bare" aria-label="Field guide" onClick={() => open('help')}>
          ?
        </button>
        <button className="bare" aria-label={muted ? 'Unmute' : 'Mute'} onClick={() => mute(!muted)}>
          <Icon name={muted ? 'mute' : 'sound'} />
        </button>
        <button className="bare" aria-label="Settings" onClick={() => open('settings')}>
          <Icon name="settings" />
        </button>
      </nav>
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
              Learn to play
            </button>
            {ongoing && (
              <button className="bare resume" onClick={() => watch(ongoing.id)}>
                ▶ Resume {matchTitle(ongoing)}
              </button>
            )}
          </div>
          <footer>
            {Object.entries(destinations).map(([k, t]) => (
              <button key={k} onClick={() => go(k)}>
                <Icon name={k} />
                {t}
                <span>↗</span>
              </button>
            ))}
          </footer>
        </main>
      )}
      {page === 'camp' && <Campaign {...{ save, update, all, solo, games, go, watch, voiceLevel }} />}
      {page === 'practice' && <Practice all={all} initial={deck} solo={solo} />}
      {page === 'puzzles' && <PuzzleLibrary {...{ expert, setExpert }} games={conn.lobby.games} play={p => solo({ puzzle: p.id })} offline={!conn.online} />}
      {page === 'lobby' && <Lobby {...{ conn, all, watch, go }} />}
      {page === 'deck' && (
        <Editor
          all={all}
          save={(k, d) => put({ ...custom, [k]: d })}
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
      {inTable && snap && b && shown && (
        <Table
          key={match}
          snap={shown === snap.view ? snap : { ...snap, view: shown }}
          chapter={chapter}
          puzzle={puzzle && {
            position: puzzle,
            next: following && (() => solo({ puzzle: following.id })),
            library: () => go('puzzles'),
            review: () => replay(b.side),
          }}
          opponent={rivalSeat && (rivalSeat.account ? '@' + rivalSeat.name : 'Guest · ' + rivalSeat.name)}
          waiting={!conn.online}
          recorded={recorded}
          logReplay={tape && { views: tape.views, index }}
          command={
            (b.winner && !puzzle) || tape
              ? undefined
              : (key, plan = {}) => {
                  const stamp = { match, revision: b.revision, branch: b.branch }
                  return key === 'reset-puzzle' && puzzle
                    ? rpc('rewind', { ...stamp, to: 0 })
                    : rpc('move', { ...stamp, key: plan.discards ? 'discard/' + key : plan.breakPlan ? 'break/' + key : key, ...plan })
                }
          }
          retry={() => conn.watch(match)}
          review={
            tape ? (
              <>
                <button onClick={closeReview}>Result</button>
                <select
                  aria-label="Perspective"
                  value={tape.perspective}
                  onChange={(e) => replay(e.target.value)}
                >
                  {(b.shared ? ['corp', 'runner', 'omni'] : [b.side]).map((s) => (
                    <option key={s}>{s}</option>
                  ))}
                </select>
                <div className="timeline">
                  <button title="Previous move" aria-label="Previous move" disabled={!index} onClick={() => step(index - 1)}>
                    <Icon name="back" />
                  </button>
                  <button
                    aria-label={speed ? 'Pause' : 'Play'}
                    title={speed ? 'Pause' : 'Play'}
                    onClick={() => {
                      if (!speed && index === tape.views.length - 1) seek(0)
                      tick(speed ? 0 : 1)
                    }}
                  >
                    <Icon name={speed ? 'pause' : 'play'} />
                  </button>
                  <button
                    title="Next move" aria-label="Next move"
                    disabled={index === tape.views.length - 1}
                    onClick={() => step(index + 1)}
                  >
                    <Icon name="arrow" />
                  </button>
                  <button title="Fast forward" aria-label="Fast forward" onClick={() => tick(speed === 2 ? 4 : 2)}>
                    {speed > 1 ? speed + '×' : '»'}
                  </button>
                  <input
                    autoFocus
                    aria-label="Decision"
                    aria-valuetext={recorded}
                    type="range"
                    value={index}
                    max={tape.views.length - 1}
                    onChange={(e) => step(+e.target.value)}
                  />
                  <small>{index + 1}/{tape.views.length}</small>
                </div>
                <button
                  onClick={() => {
                    const a = document.createElement('a')
                    a.download = 'netrunner-' + tape.perspective + '.json'
                    a.href = URL.createObjectURL(new Blob([JSON.stringify(tape)]))
                    a.click()
                    setTimeout(() => URL.revokeObjectURL(a.href), 2000)
                  }}
                >
                  Export
                </button>
              </>
            ) : finalBoard ? (
              <>
                <button onClick={closeReview}>Result</button>
                <button autoFocus disabled={!conn.online} onClick={() => replay(b.side, true)}>Previous move</button>
              </>
            ) : undefined
          }
          result={
            b.winner && !puzzle && (
              <div className="overlay" role="dialog" tabIndex={-1} aria-label="Match result">
                <article className={'panel ' + b.winner}>
                  <small>
                    {snap.view.turn > 0 && `Turn ${snap.view.turn} · `}{b.winner} wins · {snap.view.reason?.split(' · ')[0]}
                  </small>
                  {win && chapter && b.mission && b.runId !== 'lessons' ? (
                    <h1 className="milestone">{milestone(b.mission, snap.view.reason)}</h1>
                  ) : (
                    <h1>{win ? 'Victory' : 'Defeat'}</h1>
                  )}
                  <Ending view={snap.view} />
                  {outcome && (
                    <div className="resolution" data-voice={outcome.speaker}>
                      {reviewed === match ? (
                        <Replays level={voiceLevel}>
                          <Voice line={outcome} />
                        </Replays>
                      ) : (
                        <Voice line={outcome} level={voiceLevel} />
                      )}
                    </div>
                  )}
                  {isStory && !win && (
                    <p className="retryNote">
                      Retry from the start of this match. Your story choices stand. You can lower the difficulty.
                    </p>
                  )}
                  <div className="resultActions">
                    {b.runId === 'lessons' ? (
                      <>
                        {next && (
                          <button className="primary" onClick={() => startLesson(b.side, next.chapter)}>
                            {win ? 'Next · ' + next.name : 'Retry lesson'}
                          </button>
                        )}
                        <button className={next ? '' : 'primary'} onClick={() => open('learn')}>
                          Back to lessons
                        </button>
                      </>
                    ) : isStory ? (
                      <button
                        className="primary"
                        onClick={() => {
                          if (win) update(finishChapter(save, snap.view.reason))
                          go('camp')
                        }}
                      >
                        {win ? 'Continue story' : 'Back to briefing'}
                      </button>
                    ) : (
                      <button
                        className="primary"
                        onClick={async () => {
                          if (b.room && room?.match !== match) {
                            tab.set('room', b.room)
                            go('lobby')
                            return
                          }
                          const next = await rpc('rematch', { match })
                          if (next) watch(next)
                        }}
                      >
                        {b.room && room?.match !== match
                          ? 'Return to room'
                          : b.rematch
                          ? 'Rematch requested'
                          : 'Rematch'}
                      </button>
                    )}
                    <button
                      onClick={() => {
                        replayRequest.current++
                        markReviewed(match)
                        showFinalBoard(true)
                      }}
                    >
                      Final board
                    </button>
                    <button disabled={!conn.online} onClick={() => replay(b.side)}>Replay</button>
                    {!b.shared && (
                      <button disabled={b.share} onClick={() => open('share')}>
                        {b.share ? 'Sharing enabled' : 'Share all views'}
                      </button>
                    )}
                  </div>
                </article>
              </div>
            )
          }
        />
      )}
      {popup === 'learn' && <Learn games={games} watch={watch} close={() => open('')} play={startLesson} />}
      {popup && popup !== 'learn' && (
        <Modal close={() => open('')}>
          {popup === 'help' ? (
            <Guide
              chapter={inTable && (shown?.mission || b?.fullGame) ? chapter : undefined}
              goal={inTable && shown ? shown[shown.side].goal : undefined}
            />
          ) : popup === 'settings' ? (
            <Settings voices={voices} setVoices={setVoices} />
          ) : (
            <>
              <h2>Share full replay?</h2>
              <p>
                Once both players agree, either can see and export all hidden cards and decisions from this
                match. This cannot be withdrawn.
              </p>
              <button
                onClick={() => {
                  rpc('share', { match })
                  open('')
                }}
              >
                I agree
              </button>
            </>
          )}
        </Modal>
      )}
      {conn.error && (
        <button className="error" role="alert" onClick={() => conn.report('')}>
          {conn.error} ×
        </button>
      )}
    </div>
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

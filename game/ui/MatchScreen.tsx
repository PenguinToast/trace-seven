import { MatchArtwork } from './cards/artwork.ts'
import { catalogKey } from './i18n/messages.ts'
import { pending } from './disabled.ts'
import { winCondition } from '../outcomes.ts'
import type { GameTipId } from '../gameTips.ts'
import { useLanguage } from './i18n/language.tsx'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { canViewReplay, playbackVersion, reopenExpired, retiredChapter, rival, type Snapshot } from '../protocol.ts'
import { boardMove } from '../liveMove.ts'
import { getChapter } from '../story/index.ts'
import type { PuzzleListing } from '../puzzles/listing.ts'
import type { MovePlan, Side } from '../types.ts'
import { Glyph } from './icons.tsx'
import { connectionWarning, Frame, PlayNavigation, type SessionFrame } from './Frame.tsx'
import { useTableAudio } from './audio.ts'
import { boardCommand } from './client.ts'
import { useOpponentPace } from './opponentPace.ts'
import { heistTitle, matchTitle } from '../matchSearch.ts'
import { useReplayAddress } from './useReplayAddress.ts'
import { usePuzzleDay } from './puzzles.tsx'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { dailyThree, nextPuzzle, puzzleProgress, puzzleTitle, utcDay } from './puzzleLibrary.ts'
import { pendingHeist } from './heist.tsx'
import { two } from './shared.tsx'
import { finishChapter, isCurrentChapter } from './campaign/save.ts'
import { Table } from './table/Table.tsx'
import { AchievementAwards, PendingAchievements } from './achievements.tsx'
import { MatchResult } from './table/MatchResult.tsx'
import { useResultOffers } from './table/ResultOffers.tsx'
import { useMatchBoundary } from './table/matchBoundary.ts'
import { useReview } from './table/Review.tsx'
import { Perspectives } from './table/Perspectives.tsx'
import { RewindNotice, TableTalkControls, useTableChat } from './table/tableTalk.tsx'

export function WatchScreen({ frame, snap }: { frame: SessionFrame; snap: Snapshot }) {
  const { t } = useLanguage()
  const { nav, conn } = frame
  const [near, flip] = useState<Side>('runner')
  const perspective = snap.perspective!
  const both = perspective === 'omni'
  const side = both || perspective === 'public' ? near : perspective
  const shown = useMemo(() => ({ ...snap, view: { ...snap.view, side } }), [snap, side])
  const viewing = nav.route.page === 'table' ? nav.route.viewing : undefined
  const fullKey = viewing?.fullKey
  const title = t(snap.admin ? 'Admin' : 'Spectating') + ' · ' + snap.brief.title
  const back = snap.admin ? nav.returnToAdmin : () => nav.go('lobby')
  const room = snap.admin ? undefined : snap
  const warning = connectionWarning(conn.online, false)
  const chat = useTableChat(snap)
  useTableAudio(shown)
  return <MatchArtwork snap={snap}><Frame {...frame} title={title} back={back} shown={shown.view} room={room}>
    <Table key={perspective + side} snap={shown} result={null} waiting={!conn.online}
      retry={snap.admin ? undefined : () => nav.spectate({ match: snap.brief.id, ...viewing, perspective })}
      navigation={{ warning, render: (close, log) => <PlayNavigation
        {...{ frame, title, side, back, warning, close, log, room }} destination={snap.admin ? 'Admin' : 'Multiplayer'}
      /> }}
      viewingControls={dock => <>
        {snap.admin ? <div className="watchMode" title={t('Both sides visible. You do not appear in the spectator list.')}>
          <Glyph name="lock" />{t('Silent')}
        </div> : perspective !== 'public' ?
          <Perspectives value={perspective} disabled={pending(!conn.online)} choose={view => {
            if (view === 'omni') flip(side)
            nav.spectate({ match: snap.brief.id, fullKey, perspective: view })
          }} />
          : <div className="watchMode"><Glyph name="watch" /> {t('Public cards')}</div>}
        {(both || perspective === 'public') && <button className="flipBoard" onClick={() => flip(rival(side))} title={t('Flip the board')}>
          <Glyph name="swap" />{t('Flip')}
        </button>}
        {snap.allowSpectatorChat && <TableTalkControls snap={snap} chat={chat} dock={dock} offline={!conn.online} />}
        <button className="bare" onClick={back}>{t('Leave')}</button>
      </>}
    />
  </Frame></MatchArtwork>
}

async function sendMove({ brief: b, view }: Snapshot, key: string, plan: MovePlan = {}) {
  if (b.puzzle && key === 'reset-puzzle') return boardCommand(b, 'rewind', { to: 0, restart: true })
  return boardCommand(b, 'move', boardMove(view, key, plan))
}

export function MatchScreen({ frame, snap: received, puzzles = [], reviewed, markReviewed }: {
  frame: SessionFrame
  snap: Snapshot
  puzzles?: PuzzleListing[]
  reviewed: boolean
  markReviewed: () => void
}) {
  const { t: tr } = useLanguage()
  const { nav, conn, profile, audio } = frame
  const language = useLanguage()
  const { t } = language
  const { save, update } = profile
  // An unanswered request stops holding up chat, sharing and rematches at
  // the deadline, even without another board update from the server.
  const closed = reopenExpired(received.brief)
  const until = received.brief.winner ? received.brief.reopenExpiresAt : undefined
  const [tick, refresh] = useState(0)
  useEffect(() => {
    if (closed || until === undefined) return
    const update = () => refresh(n => n + 1)
    const timer = setTimeout(update, Math.min(until - Date.now(), 2_147_483_647))
    document.addEventListener('visibilitychange', update)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', update)
    }
  }, [until, closed, tick])
  const snap = useMemo(() => closed ? { ...received, undo: false, rewind: undefined } : received, [received, closed])
  const { brief: b, view } = snap
  const fromHistory = nav.route.page === 'table' && (nav.route.fromHistory || nav.route.fromProfile)
  const start = nav.route.page === 'table' ? nav.route.replay : undefined
  const review = useReview(b, markReviewed, start, nav.review, conn.report)
  useReplayAddress(nav.route, review.playback)
  const boundary = useMatchBoundary(b, nav.route.page === 'table' && !!nav.route.fresh, review.active, view, snap.cardAnimations)
  useTableAudio(snap, review.active ? review : undefined, !!boundary)
  const { playback } = review
  const shown = review.shown ?? view

  const chapter = useMemo(() => {
    if (b.runId === 'lessons' || !b.chapter || retiredChapter(b)) return
    return { ...getChapter(b.chapter, b.storyFlags, winCondition(view)), fullGame: b.fullGame }
  }, [b.runId, b.chapter, b.campaign, b.fullGame, view.winCondition, view.reason])
  const isStory = isCurrentChapter(save, b) && save.phase === 'brief'
  const fromBriefing = b.runId === 'lessons' && nav.route.page === 'table' && nav.route.fromBriefing
  const puzzle = b.puzzle ? puzzles.find(p => p.id === b.puzzle) : undefined
  const showResult = !!b.winner && (!puzzle || review.puzzleStats)
  const opponentPace = useOpponentPace(snap, !review.active && !showResult, profile)
  const [guideTip, setGuideTip] = useState<GameTipId>()
  const tips = useMemo(() => ({
    claimTip: (id: GameTipId) => profile.saveTip(id, b.id),
    learnTip: (id: GameTipId) => { void profile.saveTip(id, b.id).catch(() => {}) },
  }), [profile.saveTip, b.id])
  const allowTips = conn.online && !review.active && !b.winner && b.runId !== 'lessons' && !b.lesson
  const puzzleStats = !!puzzle && showResult
  const visit = nav.route.puzzles
  const day = usePuzzleDay(!!puzzle && visit?.daily !== undefined)
  const community = !!puzzle && isCommunityPuzzle(puzzle.id)
  const picks = puzzle && !community && visit?.daily === day ? dailyThree(puzzles, day) : undefined
  const daily = puzzle && picks?.includes(puzzle) ? picks : undefined
  const [revealed, reveal] = useState(0)
  const hintsButton = useRef<HTMLButtonElement>(null)
  const statsButton = useRef<HTMLButtonElement>(null)
  const showingPuzzleStats = useRef(false)
  const watchingSolution = useRef(false)
  useLayoutEffect(() => {
    if (showingPuzzleStats.current && !puzzleStats) statsButton.current?.focus()
    showingPuzzleStats.current = puzzleStats
  }, [puzzleStats])
  useLayoutEffect(() => {
    if (watchingSolution.current && !playback) hintsButton.current?.focus({ preventScroll: true })
    watchingSolution.current = !!playback?.solution
  }, [playback?.solution])
  const following = puzzle && !community && b.winner === b.side && nextPuzzle(puzzles, puzzle.id, conn.lobby.games, picks && !daily ? undefined : visit, day, language)
  const solved = puzzle && b.winner && puzzleProgress([b, ...conn.lobby.games], day)
  const room = b.archivedRoom ? undefined : conn.lobby.rooms.find((r) => r.id === b.room)
  const offers = useResultOffers(b, room, nav, conn, !!snap.rewind || review.active)
  const tableRoom = b.room && !b.archivedRoom && !playback ? snap : undefined
  const opponentOnline = room?.match === b.id ? room.seats[rival(b.side)]?.online : undefined
  const opponentOffline = opponentOnline === false
  const warning = connectionWarning(conn.online, opponentOffline)
  const backPage = nav.route.fromProfile ? 'profile' : fromHistory ? 'archive' : b.room ? 'lobby' : fromBriefing ? 'camp' : puzzle ? 'puzzles' : b.heist ? 'safehouse' : isStory ? 'camp' : 'home'
  const toLessons = !fromHistory && !fromBriefing && b.runId === 'lessons'
  const destination = toLessons ? 'Lessons' :
    { camp: 'Campaign', puzzles: 'Puzzles', home: 'Home', lobby: 'Multiplayer', archive: 'Match history', profile: 'Player profile', safehouse: 'Safehouse' }[backPage]
  const name = puzzle?.title ?? chapter?.title ?? matchTitle(b, t)
  const title = (playback?.solution ? t('Solution') + ' · ' : '') + (chapter && b.chapter ? two(b.chapter) + '　/　' : '') +
    (puzzle ? puzzleTitle(puzzle, t) : b.heist ? heistTitle(b.heist, t) : chapter || b.runId === 'lessons' ? t(catalogKey(name)) : name)

  function back() {
    if (review.active && (review.returnSpot.current || puzzleStats || !fromHistory)) return review.closeReview()
    if (puzzleStats) return review.closeStats()
    if (backPage === 'puzzles') return library()
    nav.go(backPage)
    if (toLessons) nav.open('learn')
  }
  function library() {
    if (community && !visit?.section) nav.browsePuzzles({ section: 'community' })
    else nav.go('puzzles')
  }
  function continueStory() {
    if (b.winner === b.side) update(finishChapter(save, winCondition(view)))
    nav.go('camp')
  }
  if (start && !review.active && review.loading) {
    return <Frame {...frame} title={title} back={back}>
      <main className="sheet" role="status">{tr('Loading replay…')}</main>
    </Frame>
  }

  return (
    <MatchArtwork snap={snap} tape={playback?.tape}><Frame
      {...frame}
      title={title}
      back={back}
      shown={shown}
      room={tableRoom}
      position={playback?.solution ? undefined : {
        match: b.id, branch: b.branch, step: snap.step ?? b.revision,
        perspective: playback?.tape.perspective ?? b.side, move: playback?.index,
        formatVersion: playback?.tape.moves ? playbackVersion : undefined,
      }}
      guideChapter={shown.mission || b.fullGame ? chapter : undefined}
      guideTip={guideTip}
      opponentOffline={opponentOffline}
    >
      <Table
        key={playback?.tape.perspective}
        snap={playback ? { ...snap, view: shown, perspective: playback.tape.perspective,
          cardBacks: playback.tape.cardBacks, cardAnimations: playback.tape.cardAnimations } : snap}
        navigation={{
          warning, report: () => nav.open('report'),
          afterAbandon: b.heist ? () => nav.go('heist') : undefined,
          render: (close, log) => <PlayNavigation
            {...{ frame, title, back, destination, warning, close, log }} side={shown.side} room={tableRoom}
          />,
        }}
        chapter={chapter}
        boundary={boundary}
        puzzle={puzzle && {
          position: puzzle, account: frame.account,
          daily: daily && {
            index: daily.indexOf(puzzle) + 1,
            count: daily.filter(p => solved && solved.today.has(p.id)).length,
            previous: !!b.winner && b.winner === b.side && (!b.puzzleSolvedAt || utcDay(b.puzzleSolvedAt) !== day),
          },
          next: following ? () => nav.playPuzzle(following.id, visit) : undefined,
          complete: !community && !!solved && puzzles.every(p => solved.done.has(p.id)),
          demonstrate: review.demonstrate, hintsButton, revealed, reveal,
          library,
          review: () => review.replay(b.side),
          stats: b.totals || canViewReplay(b, b.side) ? review.openStats : undefined, statsButton,
        }}
        opponentOnline={opponentOnline}
        opponentPace={opponentPace}
        waiting={!conn.online}
        seenTips={profile.seenTips}
        claimTip={allowTips && !nav.popup ? tips.claimTip : undefined}
        learnTip={allowTips ? tips.learnTip : undefined}
        openTips={id => { setGuideTip(id); nav.open('tips') }}
        command={review.active || showResult ? undefined : (key, plan) =>
          key === 'reset-puzzle' && puzzle && reopenExpired(b)
            ? nav.playPuzzle(puzzle.id, visit, undefined, b.id) : sendMove(snap, key, plan)}
        retry={() => conn.watch(b.id)}
        review={review.active ? review : undefined}
        result={showResult && (
          <MatchResult
            awards={b.winner === b.side && snap.rewards && <AchievementAwards profile={profile} ids={snap.rewards} />}
            {...{ snap, chapter, puzzle, nav, review, reviewed, room, boundary, offers }}
            fromBriefing={fromBriefing}
            continueStory={isStory ? continueStory : undefined}
            heistCollection={b.heist && pendingHeist(nav.games, profile.heist)?.id === b.id ? profile.heist : undefined}
            voiceLevel={audio.voiceLevel}
            online={conn.online}
          />
        )}
      />
      {!review.active && snap.pendingAchievements && <PendingAchievements ids={snap.pendingAchievements} owned={profile.rewards} />}
      {b.room && <RewindNotice key={b.id} snap={snap} />}
    </Frame></MatchArtwork>
  )
}

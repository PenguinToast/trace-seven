import { useMemo } from 'react'
import { movePrefix, retiredChapter, rival, type Brief, type Snapshot } from '../protocol.ts'
import { getChapter } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { MovePlan } from '../types.ts'
import { connectionWarning, Frame, PlayNavigation, type SessionFrame } from './Frame.tsx'
import { useTableAudio } from './audio.ts'
import { boardCommand } from './client.ts'
import { matchTitle } from './navigation.ts'
import { nextPuzzle } from './puzzles.tsx'
import { two } from './shared.tsx'
import { finishChapter, isCurrentChapter } from './campaign/save.ts'
import { Table } from './table/Table.tsx'
import { MatchResult } from './table/MatchResult.tsx'
import { useReview, ReviewControls } from './table/Review.tsx'
import { TableTalk } from './table/tableTalk.tsx'

function sendMove(b: Brief, key: string, plan: MovePlan = {}) {
  if (b.puzzle && key === 'reset-puzzle') return boardCommand(b, 'rewind', { to: 0 })
  const prefix = plan.discards ? movePrefix.discard : plan.breakPlan ? movePrefix.break : ''
  return boardCommand(b, 'move', { key: prefix + key, ...plan })
}

export function MatchScreen({ frame, snap, reviewed, markReviewed }: {
  frame: SessionFrame
  snap: Snapshot
  reviewed: boolean
  markReviewed: () => void
}) {
  const { nav, conn, profile, audio } = frame
  const { save, update } = profile
  const { brief: b, view } = snap
  const review = useReview(b, markReviewed)
  useTableAudio(snap, review.active)
  const { playback, recorded } = review
  const shown = playback ? playback.tape.views[playback.index] : view

  const chapter = useMemo(() => {
    if (b.runId === 'lessons' || !b.chapter || retiredChapter(b)) return
    return { ...getChapter(b.chapter, b.storyFlags, view.reason), fullGame: b.fullGame }
  }, [b.runId, b.chapter, b.campaign, b.fullGame, view.reason])
  const isStory = isCurrentChapter(save, b) && save.phase === 'brief'
  const fromBriefing = b.runId === 'lessons' && nav.route.page === 'table' && nav.route.fromBriefing
  const puzzle = b.puzzle ? findPuzzle(b.puzzle) : undefined
  const following = puzzle && nextPuzzle(puzzle.id, conn.lobby.games)
  const room = conn.lobby.rooms.find((r) => r.id === b.room)
  const opponentOnline = room?.match === b.id ? room.seats[rival(b.side)]?.online : undefined
  const opponentOffline = opponentOnline === false
  const warning = connectionWarning(conn.online, opponentOffline)
  const backPage = b.room ? 'lobby' : fromBriefing ? 'camp' : puzzle ? 'puzzles' : isStory ? 'camp' : 'home'
  const toLessons = !fromBriefing && b.runId === 'lessons'
  const destination = toLessons ? 'Lessons' : { camp: 'Campaign', puzzles: 'Puzzles', home: 'Home', lobby: 'Multiplayer' }[backPage]
  const title = (chapter && b.chapter ? two(b.chapter) + '　/　' : '') + (chapter?.title ?? matchTitle(b))

  function back() {
    if (review.active) return review.closeReview()
    nav.go(backPage)
    if (toLessons) nav.open('learn')
  }
  function continueStory() {
    if (b.winner === b.side) update(finishChapter(save, view.reason))
    nav.go('camp')
  }

  return (
    <Frame
      {...frame}
      title={title}
      back={back}
      shown={shown}
      guideChapter={shown.mission || b.fullGame ? chapter : undefined}
      opponentOffline={opponentOffline}
    >
      <Table
        snap={playback ? { ...snap, view: shown } : snap}
        navigation={{
          warning,
          render: (close, log) => <PlayNavigation
            {...{ frame, title, back, destination, warning, close, log }} side={shown.side}
          />,
        }}
        chapter={chapter}
        puzzle={puzzle && {
          position: puzzle,
          next: following && (() => nav.solo({ puzzle: following.id })),
          library: () => nav.go('puzzles'),
          review: () => review.replay(b.side),
        }}
        opponentOnline={opponentOnline}
        waiting={!conn.online}
        recorded={recorded}
        logReplay={playback && { views: playback.tape.views, index: playback.index }}
        command={review.active || (b.winner && !puzzle) ? undefined : (key, plan) => sendMove(b, key, plan)}
        retry={() => conn.watch(b.id)}
        review={review.active && <>
          <ReviewControls b={b} online={conn.online} review={review} />
          {snap.rewind && <TableTalk snap={snap} offline={!conn.online} />}
        </>}
        result={b.winner && !puzzle && (
          <MatchResult
            {...{ snap, chapter, nav, review, reviewed, room }}
            fromBriefing={fromBriefing}
            continueStory={isStory ? continueStory : undefined}
            voiceLevel={audio.voiceLevel}
            online={conn.online}
          />
        )}
      />
    </Frame>
  )
}

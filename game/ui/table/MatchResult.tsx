import { winCondition } from '../../outcomes.ts'
import { useEffect, useState, type CSSProperties } from 'react'
import { rival, type Brief, type RoomInfo, type Snapshot } from '../../protocol.ts'
import { SiteScene } from '../art/SiteScene.tsx'
import { StoryPainting } from '../campaign/scene.tsx'
import type { Chapter } from '../../story/index.ts'
import type { Navigation } from '../navigation.ts'
import { ended, jobNames, raid, type Collection } from '../../heist/model.ts'
import { levels } from '../heistSymbols.ts'
import { missionName } from '../heistContracts.tsx'
import { HeistResult, heistNext } from '../heist.tsx'
import { Voice } from '../campaign/dialogue.tsx'
import { Replays } from '../campaign/speech.tsx'
import { completedLesson, exercise, nextLesson } from '../../story/course.ts'
import { milestone } from '../campaign/mission.tsx'
import { ReportButton } from '../BugReport.tsx'
import { adaptiveSkill, playerName } from '../playerName.ts'
import { ResultOffers } from './ResultOffers.tsx'
import { CurrentResources } from './ChangeFeedback.tsx'
import { Ending } from './ending.tsx'
import { TableTalk } from './tableTalk.tsx'
import { ShareReplay } from './ShareReplay.tsx'
import { RoomTitle } from './ViewingLinks.tsx'
import type { MatchReview } from './Review.tsx'
import type { Boundary } from './matchBoundary.ts'
import { boundaryHeading, chapterShot } from './boundaryArt.ts'
import './matchResult.css'

// A flatline or concession in a side job can end the entire heist. Keep
// that site's illustration, so the result doesn't suggest HQ was played.
function ResultScene({ b, chapter }: { b: Brief; chapter?: Chapter }) {
  const h = b.heist
  const site = h && raid(h)
  const location = chapter?.location ?? (h && (site ? missionName(site) : jobNames[h.job]))
  const detail = chapter?.time ?? (h && 'Security ' + levels[h.security - 1])
  return <div className="resultScene">
    <div className="resultFrame">
      {chapter ? <StoryPainting shot={chapterShot(chapter)} /> : <SiteScene job={site?.job ?? 'headquarters'} />}
      <div className="resultStamp">
        <small>{detail}</small>
        <strong>{location}</strong>
      </div>
    </div>
  </div>
}

export function MatchResult({
  snap, chapter, continueStory, fromBriefing, nav, voiceLevel, reviewed, review, online, room, heistCollection, boundary,
}: {
  snap: Snapshot
  chapter?: Chapter
  continueStory?: () => void
  fromBriefing: boolean
  nav: Navigation
  voiceLevel: number
  reviewed: boolean
  review: MatchReview
  room?: RoomInfo
  online: boolean
  heistCollection?: Collection
  boundary?: Boundary
}) {
  const { brief: b } = snap
  const win = b.winner === b.side
  const condition = winCondition(snap.view) ?? winCondition(b)
  const heistEnding = b.heist && (condition === 'jobComplete' || condition === 'bonusSecured' || condition === 'lockdown')
  const raidResult = !!b.heist?.sites && !ended(b)
  const lesson = exercise(b)
  const complete = lesson && completedLesson(b)
  const next = complete && nextLesson(b, nav.games)
  const outcome = b.mission && chapter && (win ? chapter.winLine : chapter.lossLine)
  const { go, open, startLesson } = nav
  const { finalBoard, replay } = review
  const moving = !!boundary?.animate
  const film = boundary?.style === 'crosscut'
  // Start dialogue at the reveal instead of talking over the last card's
  // impact. Skipping releases the voice immediately. Reviewing never autoplays.
  const [autoplay] = useState(() => !reviewed && (!boundary || boundary.live))
  const [revealed, reveal] = useState(false)
  useEffect(() => {
    if (!outcome || !autoplay || !moving) return
    const timer = window.setTimeout(() => reveal(true), boundary.ms * .35)
    return () => window.clearTimeout(timer)
  }, [moving, autoplay, outcome, boundary?.ms])
  const speaking = !moving || revealed

  return (
    <div className={'overlay' + (boundary ? ' matchEnd ' + b.winner : '')}
      role="dialog" tabIndex={-1} aria-label="Match result"
      data-result-style={boundary?.style} data-entering={moving || undefined}
      style={boundary ? { '--end-time': boundary.ms + 'ms' } as CSSProperties : undefined}
      onKeyDown={moving ? e => {
        if (e.key === 'Escape' && !e.defaultPrevented && !(e.target as Element).closest('dialog')) {
          e.preventDefault()
          boundary.skip()
        }
      } : undefined}
      onClickCapture={moving ? boundary.skip : undefined}
      onFocusCapture={moving ? e => {
        if ((e.target as Element).closest('.panel')) boundary.skip()
      } : undefined}>
      {moving && <button type="button" className="skipResult" aria-label="Skip result animation">Skip</button>}
      {film && <ResultScene b={b} chapter={chapter} />}
      <article className={'panel ' + b.winner}>
        {boundary && <small className="resultContext">{boundaryHeading(b, chapter)}</small>}
        <small>
          {lesson ? lesson.name + ' · ' : snap.view.turn > 0 && `Turn ${snap.view.turn} · `}
          {b.heistAbandoned && condition === 'concession' ? b.title :
            <>{b.winner} wins{!lesson && !raidResult && snap.view.reason && ' · ' + snap.view.reason.split(' · ')[0]}</>}
        </small>
        {b.heist ? <HeistResult m={b} /> : win && chapter && b.mission && b.runId !== 'lessons' ? (
          <h1 className="milestone">{milestone(b.mission, condition)}</h1>
        ) : (
          <h1>{complete ? (next ? 'Lesson complete' : 'Course complete') : win ? 'Victory' : 'Defeat'}</h1>
        )}
        {b.opponent && <div className="resultOpponent">
          vs <bdi>{playerName(b.opponent)}</bdi>
          {snap.viewing && <RoomTitle snap={snap} offline={!online} />}
        </div>}
        {snap.botTier !== undefined && <p className="resultOpponent">
          Adaptive · Finished on {adaptiveSkill(snap.botTier)}
        </p>}
        {!b.heistAbandoned && !heistEnding &&
          <Ending view={snap.view} lesson={lesson} />}
        {complete && <section className="lessonNext">
          {fromBriefing && <button className="primary" onClick={() => go('camp')}>Return to briefing</button>}
          {next ? <>
            <button className={fromBriefing ? '' : 'primary ' + next.side}
              onClick={() => startLesson(next)}>
              {next.side === b.side ? 'Next' : next.side === 'corp' ? 'Switch to Corp' : 'Switch to Runner'} · {next.name}
            </button>
            <p>{next.learns}</p>
          </> : <>
            {!fromBriefing && <button className="primary" onClick={() => go('camp')}>Second Shift campaign</button>}
            <p>You’ve played both sides. Standard games go to 7 points. Try Second Shift or choose a deck in Skirmish.</p>
          </>}
        </section>}
        {!complete && !raidResult && <CurrentResources view={snap.view} />}
        {outcome && (
          <div className="resolution" data-voice={outcome.speaker}>
            {!autoplay ? (
              <Replays level={voiceLevel}>
                <Voice line={outcome} />
              </Replays>
            ) : (
              <Voice line={outcome} level={speaking ? voiceLevel : 0} />
            )}
          </div>
        )}
        {continueStory && !win && (
          <p className="retryNote">
            Rewind to an earlier decision or retry from the briefing, where you can lower the difficulty.
          </p>
        )}
        <div className="resultActions">
          {nav.route.page === 'table' && nav.route.fromHistory && (
            <button onClick={() => go('archive')}>Match history</button>
          )}
          {b.runId === 'lessons' ? (
            <>
              {fromBriefing && !complete && <button onClick={() => go('camp')}>Return to briefing</button>}
              {!win && lesson && (
                <button className={complete ? '' : 'primary'} onClick={() => startLesson(lesson)}>
                  Retry lesson
                </button>
              )}
              <button onClick={() => open('learn')}>
                Back to lessons
              </button>
            </>
          ) : continueStory ? (
            <button className="primary" onClick={continueStory}>
              {win ? 'Continue story' : 'Back to briefing'}
            </button>
          ) : b.heist ? (
            <button className="primary runner" onClick={() => go('heist')}>{heistNext(b, heistCollection)}</button>
          ) : !b.room && (
            <button className="primary" disabled={!online} onClick={() => nav.soloRematch(b)}>Rematch</button>
          )}
          <TableTalk snap={snap} offline={!online}
            opponentOnline={room?.match === b.id ? room.seats[rival(b.side)]?.online : undefined} />
          <button onClick={finalBoard}>Final board</button>
          <button disabled={!online || review.loading} onClick={() => replay(b.side)}>
            {review.loading ? 'Loading…' : 'Replay'}
          </button>
          <ShareReplay game={b} disabled={!online} label />
        </div>
        {b.room && <ResultOffers b={b} room={room} nav={nav} disabled={!online || !!snap.rewind} />}
        <ReportButton open={() => open('report')} />
      </article>
    </div>
  )
}

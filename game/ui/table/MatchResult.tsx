import { rival, type RoomInfo, type Snapshot } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Navigation } from '../navigation.ts'
import { ended, type Collection } from '../../heist/model.ts'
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
import { ViewingLinks } from './ViewingLinks.tsx'
import type { MatchReview } from './Review.tsx'

export function MatchResult({
  snap, chapter, continueStory, fromBriefing, nav, voiceLevel, reviewed, review, online, room, heistCollection,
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
}) {
  const { brief: b } = snap
  const win = b.winner === b.side
  const raidResult = !!b.heist?.sites && !ended(b)
  const lesson = exercise(b)
  const complete = lesson && completedLesson(b)
  const next = complete && nextLesson(b, nav.games)
  const outcome = b.mission && chapter && (win ? chapter.winLine : chapter.lossLine)
  const { go, open, startLesson } = nav
  const { finalBoard, replay } = review

  return (
    <div className="overlay" role="dialog" tabIndex={-1} aria-label="Match result">
      <article className={'panel ' + b.winner}>
        <small>
          {lesson ? lesson.name + ' · ' : snap.view.turn > 0 && `Turn ${snap.view.turn} · `}
          {b.heistAbandoned && b.reason === 'Concession' ? b.title :
            <>{b.winner} wins{!lesson && !raidResult && snap.view.reason && ' · ' + snap.view.reason.split(' · ')[0]}</>}
        </small>
        {b.heist ? <HeistResult m={b} /> : win && chapter && b.mission && b.runId !== 'lessons' ? (
          <h1 className="milestone">{milestone(b.mission, snap.view.reason)}</h1>
        ) : (
          <h1>{complete ? (next ? 'Lesson complete' : 'Course complete') : win ? 'Victory' : 'Defeat'}</h1>
        )}
        {b.opponent && <p className="resultOpponent">vs <bdi>{playerName(b.opponent)}</bdi></p>}
        {snap.botTier !== undefined && <p className="resultOpponent">
          Adaptive · Finished on {adaptiveSkill(snap.botTier)}
        </p>}
        {!b.heistAbandoned && (!b.heist || !['Job complete', 'Bonus secured', 'Lockdown'].includes(b.reason ?? '')) &&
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
            {reviewed ? (
              <Replays level={voiceLevel}>
                <Voice line={outcome} />
              </Replays>
            ) : (
              <Voice line={outcome} level={voiceLevel} />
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
          {snap.viewing && <ViewingLinks snap={snap} offline={!online} />}
          <TableTalk snap={snap} offline={!online}
            opponentOnline={room?.match === b.id ? room.seats[rival(b.side)]?.online : undefined} />
          <button onClick={finalBoard}>Final board</button>
          <button disabled={!online || review.loading} onClick={() => replay(b.side)}>
            {review.loading ? 'Loading…' : 'Replay'}
          </button>
        </div>
        {b.room && <ResultOffers b={b} room={room} nav={nav} disabled={!online || !!snap.rewind} />}
        <ReportButton open={() => open('report')} />
      </article>
    </div>
  )
}

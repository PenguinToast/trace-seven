import { useState } from 'react'
import { rewindBlock, type Snapshot } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Navigation } from '../navigation.ts'
import { Voice } from '../campaign/dialogue.tsx'
import { Replays } from '../campaign/speech.tsx'
import { Modal } from '../shared.tsx'
import { completedLesson, exercise, nextLesson } from '../../story/course.ts'
import { milestone } from '../campaign/mission.tsx'
import { boardCommand } from '../client.ts'
import { tab } from '../storage.ts'
import { CurrentResources } from './ChangeFeedback.tsx'
import { Ending } from './ending.tsx'
import { TableTalk } from './tableTalk.tsx'
import type { Review } from './Review.tsx'

export function MatchResult({
  snap, chapter, continueStory, fromBriefing, nav, voiceLevel, reviewed, review, online,
}: {
  snap: Snapshot
  chapter?: Chapter
  continueStory?: () => void
  fromBriefing: boolean
  nav: Navigation
  voiceLevel: number
  reviewed: boolean
  review: Review
  online: boolean
}) {
  const [shareRevision, setShareRevision] = useState<number>()
  const { brief: b } = snap
  const blocked = rewindBlock(b)
  const win = b.winner === b.side
  const lesson = exercise(b)
  const complete = lesson && completedLesson(b)
  const next = complete && nextLesson(b, nav.games)
  const outcome = b.mission && chapter && (win ? chapter.winLine : chapter.lossLine)
  const { go, open, watch, startLesson } = nav
  const { finalBoard, replay } = review
  const returnTo = b.rematched && b.room
  async function rematch() {
    if (returnTo) {
      tab.set('room', returnTo)
      go('lobby')
      return
    }
    const id = await boardCommand<string | undefined>(b, 'rematch')
    if (id) watch(id)
  }

  return (
    <div className="overlay" role="dialog" tabIndex={-1} aria-label="Match result">
      <article className={'panel ' + b.winner}>
        <small>
          {snap.view.turn > 0 && `Turn ${snap.view.turn} · `}{b.winner} wins · {snap.view.reason?.split(' · ')[0]}
        </small>
        {win && chapter && b.mission && b.runId !== 'lessons' ? (
          <h1 className="milestone">{milestone(b.mission, snap.view.reason)}</h1>
        ) : (
          <h1>{complete ? (next ? 'Lesson complete' : 'Course complete') : win ? 'Victory' : 'Defeat'}</h1>
        )}
        <Ending view={snap.view} />
        {complete && <section className="lessonNext">
          {fromBriefing && <button className="primary" onClick={() => go('camp')}>Return to briefing</button>}
          {next ? <>
            <button className={fromBriefing ? '' : 'primary ' + next.side}
              onClick={() => startLesson(next.side, next.chapter)}>
              {next.side === b.side ? 'Next' : next.side === 'corp' ? 'Switch to Corp' : 'Switch to Runner'} · {next.name}
            </button>
            <p>{next.learns}</p>
          </> : <>
            {!fromBriefing && <button className="primary" onClick={() => go('camp')}>Second Shift campaign</button>}
            <p>You’ve played both sides. Try Second Shift or choose a deck in Skirmish.</p>
          </>}
        </section>}
        {!complete && <CurrentResources view={snap.view} />}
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
          {b.runId === 'lessons' ? (
            <>
              {fromBriefing && !complete && <button onClick={() => go('camp')}>Return to briefing</button>}
              {!win && lesson && (
                <button className={complete ? '' : 'primary'} onClick={() => startLesson(b.side, b.chapter)}>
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
          ) : (
            <button className="primary" disabled={!online || !!snap.rewind} onClick={rematch}
              title={b.room && !returnTo ? 'Rewind closes once both players agree to a rematch.' : undefined}>
              {returnTo ? 'Return to room' : b.rematch ? 'Rematch requested' : 'Rematch'}
            </button>
          )}
          <TableTalk snap={snap} offline={!online} />
          <button onClick={finalBoard}>Final board</button>
          <button disabled={!online} onClick={() => replay(b.side)}>Replay</button>
          {!b.shared && (
            <button disabled={!online || b.share || !!snap.rewind} onClick={() => setShareRevision(b.revision)}>
              {b.share ? 'Sharing enabled' : 'Share all views'}
            </button>
          )}
        </div>
        {blocked && <p className="retryNote">{blocked}</p>}
      </article>
      {shareRevision === b.revision && !b.share && !snap.rewind && (
        <Modal close={() => setShareRevision(undefined)}>
          <h2>Share full replay?</h2>
          <p>
            Once both players agree, either can see and export all hidden cards and decisions from this
            match. Sharing is permanent and closes rewind for this match.
          </p>
          <button
            onClick={() => {
              boardCommand(b, 'share')
              setShareRevision(undefined)
            }}
          >
            I agree
          </button>
        </Modal>
      )}
    </div>
  )
}

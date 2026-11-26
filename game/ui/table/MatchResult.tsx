import { useState } from 'react'
import type { Snapshot, RoomInfo } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Navigation } from '../navigation.ts'
import { Voice } from '../campaign/dialogue.tsx'
import { Replays } from '../campaign/speech.tsx'
import { Modal } from '../shared.tsx'
import { nextLesson } from '../campaign/learning.tsx'
import { milestone } from '../campaign/mission.tsx'
import { rpc } from '../client.ts'
import { tab } from '../storage.ts'
import { CurrentResources } from './ChangeFeedback.tsx'
import { Ending } from './ending.tsx'
import type { Review } from './Review.tsx'

export function MatchResult({
  snap, chapter, room, continueStory, nav, voiceLevel, reviewed, review, online,
}: {
  snap: Snapshot
  chapter?: Chapter
  room?: RoomInfo
  continueStory?: () => void
  nav: Navigation
  voiceLevel: number
  reviewed: boolean
  review: Review
  online: boolean
}) {
  const [sharing, setSharing] = useState(false)
  const { brief: b } = snap
  const match = b.id
  const win = b.winner === b.side
  const next = b.runId === 'lessons' ? nextLesson(b) : undefined
  const outcome = b.mission && chapter && (win ? chapter.winLine : chapter.lossLine)
  const { go, open, watch, startLesson } = nav
  const { finalBoard, replay } = review
  const returnTo = b.room && room?.match !== match ? b.room : undefined
  async function rematch() {
    if (returnTo) {
      tab.set('room', returnTo)
      go('lobby')
      return
    }
    const id = await rpc<string | undefined>('rematch', { match })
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
          <h1>{win ? b.runId === 'lessons' ? 'Lesson complete' : 'Victory' : 'Defeat'}</h1>
        )}
        <Ending view={snap.view} />
        {win && b.runId === 'lessons' && <p>{next
          ? 'Up next · ' + next.learns
          : 'Ready to try a standard game? Choose a deck in Skirmish and play to 7 points. Or try the lessons on the other side.'}</p>}
        <CurrentResources view={snap.view} />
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
          ) : continueStory ? (
            <button className="primary" onClick={continueStory}>
              {win ? 'Continue story' : 'Back to briefing'}
            </button>
          ) : (
            <button className="primary" onClick={rematch}>
              {returnTo ? 'Return to room' : b.rematch ? 'Rematch requested' : 'Rematch'}
            </button>
          )}
          <button onClick={finalBoard}>Final board</button>
          <button disabled={!online} onClick={() => replay(b.side)}>Replay</button>
          {!b.shared && (
            <button disabled={b.share} onClick={() => setSharing(true)}>
              {b.share ? 'Sharing enabled' : 'Share all views'}
            </button>
          )}
        </div>
      </article>
      {sharing && (
        <Modal close={() => setSharing(false)}>
          <h2>Share full replay?</h2>
          <p>
            Once both players agree, either can see and export all hidden cards and decisions from this
            match. This cannot be withdrawn.
          </p>
          <button
            onClick={() => {
              rpc('share', { match })
              setSharing(false)
            }}
          >
            I agree
          </button>
        </Modal>
      )}
    </div>
  )
}

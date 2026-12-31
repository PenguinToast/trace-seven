import { catalogKey } from '../i18n/messages.ts'
import { pending } from '../disabled.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { LessonText } from './LessonText.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { winCondition } from '../../outcomes.ts'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type CSSProperties } from 'react'
import { canViewReplay, neuralLevel, rewindBlock, rival, type Brief, type RoomInfo, type Snapshot } from '../../protocol.ts'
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
import { matchOpponent } from '../../matchSearch.ts'
import { ResultOffers, type useResultOffers } from './ResultOffers.tsx'
import { CurrentResources } from './ChangeFeedback.tsx'
import { Scorecard, ScoreHeader } from './Scorecard.tsx'
import { debrief } from '../heistProgress.tsx'
import type { PuzzleListing } from '../../puzzles/listing.ts'
import { puzzleFailure, puzzleTitle } from '../puzzleLibrary.ts'
import { TableTalk } from './tableTalk.tsx'
import { ShareReplay } from './ShareReplay.tsx'
import { RoomTitle } from './ViewingLinks.tsx'
import type { MatchReview } from './Review.tsx'
import type { Boundary } from './matchBoundary.ts'
import { boundaryHeading, chapterShot } from './boundaryArt.ts'
import { resultUsesPoints } from './boundaryPolicy.ts'
import { VictoryStage } from './VictoryStage.tsx'
import './matchResult.css'

// A flatline or concession in a side job can end the entire heist. Keep
// that site's illustration, so the result doesn't suggest HQ was played.
function ResultScene({ b, chapter }: { b: Brief; chapter?: Chapter }) {
  const { t } = useLanguage()
  const h = b.heist
  const site = h && raid(h)
  const location = chapter?.location ?? (h && (site ? missionName(site) : jobNames[h.job]))
  const detail = chapter?.time ? t(catalogKey(chapter.time)) : h && t('Security {0}', { 0: levels[h.security - 1] })
  return <div className="resultScene">
    <div className="resultFrame">
      {chapter ? <StoryPainting shot={chapterShot(chapter)} /> : <SiteScene job={site?.job ?? 'headquarters'} />}
      <div className="resultStamp">
        <small>{detail}</small>
        <strong>{location && t(catalogKey(location))}</strong>
      </div>
    </div>
  </div>
}

export function MatchResult({
  snap, chapter, puzzle, continueStory, fromBriefing, nav, voiceLevel, reviewed, review, online, room, heistCollection, boundary, awards, offers,
}: {
  awards?: ReactNode
  snap: Snapshot
  chapter?: Chapter
  puzzle?: PuzzleListing
  continueStory?: () => void
  fromBriefing: boolean
  nav: Navigation
  voiceLevel: number
  reviewed: boolean
  review: MatchReview
  room?: RoomInfo
  offers: ReturnType<typeof useResultOffers>
  online: boolean
  heistCollection?: Collection
  boundary?: Boundary
}) {
  const { t, translate } = useLanguage()
  const { brief: b } = snap
  const win = b.winner === b.side
  const condition = winCondition(snap.view) ?? winCondition(b)
  const heistEnding = b.heist && (condition === 'jobComplete' || condition === 'bonusSecured' || condition === 'lockdown')
  const raidResult = !!b.heist?.sites && !ended(b)
  const lesson = exercise(b)
  const complete = lesson && completedLesson(b)
  const next = complete && nextLesson(b, nav.games)
  const outcome = b.winner !== 'draw' && b.mission && chapter && (win ? chapter.winLine : chapter.lossLine)
  const { go, open, startLesson } = nav
  const { view } = snap
  const explain = !b.heistAbandoned && !heistEnding && (!puzzle || condition === 'flatline')
  const points = explain && !puzzle && resultUsesPoints({
    room: b.room, fullGame: b.fullGame, mission: view.mission?.id ?? b.mission, lesson: lesson?.key ?? b.lesson,
  }, condition)
  const available = canViewReplay(b, b.side)
  const canPlay = available && (online || !!review.file) && !review.loading
  const replayLabel = t(b.room ? 'Replay' : 'Full replay')
  const scroll = useRef<HTMLDivElement>(null)
  const [more, expand] = useState(false)
  const toggle = useRef<HTMLButtonElement>(null)
  const { returnSpot } = review
  function leave(action: 'move' | 'board' | 'replay') {
    returnSpot.current = { action, scroll: scroll.current?.scrollTop ?? 0 }
  }
  useLayoutEffect(() => {
    const spot = returnSpot.current, el = scroll.current
    if (!spot || !el) return
    const target = spot.action === 'move' ? '.playStat' : '[data-review="' + spot.action + '"]'
    el.parentElement?.querySelector<HTMLButtonElement>(target)?.focus({ preventScroll: true })
    el.scrollTop = spot.scroll
  }, [returnSpot])
  const heading = b.winner === 'draw' ? 'Game drawn' : b.heist ? b.heistAbandoned ? 'Heist abandoned' :
    raidResult ? win ? 'Raid complete' : 'Raid lost' : debrief(b)
    : puzzle ? win ? 'Puzzle solved' : puzzleFailure(puzzle, condition)
    : complete ? next ? 'Lesson complete' : 'Course complete'
    : win && chapter && b.mission ? milestone(b.mission, condition)
    : win ? 'Victory' : 'Defeat'
  const context = [
    puzzle ? puzzleTitle(puzzle, t) : lesson ? t(catalogKey(lesson.name)) : (chapter || b.heist) && translate(boundaryHeading(b, chapter)),
    !puzzle && view.turn > 0 && t('Turn') + ' ' + view.turn,
    explain && condition === 'points' && view.winner && view.winner !== 'draw' ? t('Target {n}', { n: view[view.winner].goal }) :
      !puzzle && !complete && !raidResult && !b.heistAbandoned && view.reason && t(catalogKey(view.reason.split(' · ')[0])),
  ].filter(Boolean).join(' · ')
  const moving = !!boundary?.animate
  const film = boundary?.style === 'crosscut'
  // Start dialogue at the reveal instead of talking over the last card's
  // impact. Skipping releases the voice immediately. Reviewing never autoplays.
  const [autoplay] = useState(() => !reviewed && (!boundary || boundary.live))
  const [revealed, reveal] = useState(false)
  useEffect(() => {
    if (!outcome || !autoplay || !moving) return
    const timer = window.setTimeout(() => reveal(true), boundary.ms * (boundary.finale ? .8 : .35))
    return () => window.clearTimeout(timer)
  }, [moving, autoplay, outcome, boundary?.ms, boundary?.finale])
  const speaking = !moving || revealed

  return (
    <div className={'overlay matchEnd ' + b.winner}
      role="dialog" tabIndex={-1} aria-label={t('Match result')}
      data-expandable={review.expandable || undefined}
      data-result-style={boundary?.style ?? 'handshake'} data-entering={moving || undefined}
      style={boundary ? { '--end-time': boundary.ms + 'ms' } as CSSProperties : undefined}
      onKeyDown={e => {
        if (e.key === 'Escape' && !e.defaultPrevented && !(e.target as Element).closest('dialog')) {
          if (moving) boundary.skip()
          else if (more) { expand(false); toggle.current?.focus() }
          else if (puzzle) review.closeStats()
          else return
          e.preventDefault()
        }
      }}
      onClickCapture={moving ? boundary.skip : undefined}
      onFocusCapture={moving ? e => {
        if ((e.target as Element).closest('.panel')) boundary.skip()
      } : undefined}>
      {moving && <button type="button" className="skipResult" aria-label={t('Skip result animation')}>{t('Skip')}</button>}
      {moving && boundary.finale && <VictoryStage finale={boundary.finale} view={view} choices={snap.cardAnimations} />}
      {film && <ResultScene b={b} chapter={chapter} />}
      <article className={'panel matchStats ' + b.winner}>
        <div className="recapScroll" ref={scroll} data-multiplayer={!!b.room || undefined}>
          <ScoreHeader view={view} points={points}
            heading={<h1 className={chapter || b.heist || lesson || puzzle ? 'milestone' : undefined}>{t(catalogKey(heading))}</h1>}
            context={context} />
          {awards}
          {b.heist && <HeistResult m={b} />}
          {b.opponent && <div className="resultOpponent">
            {t('vs')} <bdi>{matchOpponent(b, t, chapter)}</bdi>
            {snap.viewing && <RoomTitle snap={snap} offline={!online} />}
          </div>}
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
          <Scorecard {...{ view, review, lesson, explain, available, canPlay, online, moving }} puzzle={!!puzzle}
            replay={step => { leave('move'); review.replayStat(step) }} />
          {complete && <section className="lessonNext">
            <p><LessonText>{next ? next.learns :
              'You’ve played both sides. Standard games go to 7 agenda points. Try Second Shift or choose a deck in Skirmish.'}</LessonText></p>
          </section>}
          {!complete && !raidResult && condition !== 'points' && <CurrentResources view={snap.view} />}
          {continueStory && !win && (
            <p className="retryNote">
              {t(rewindBlock(b) ? 'Retry from the briefing, where you can lower the difficulty.'
                : 'Rewind to an earlier decision or retry from the briefing, where you can lower the difficulty.')}
            </p>
          )}
          {b.room && <ResultOffers b={b} nav={nav} actions={offers} />}
        </div>
        <div className="resultActions" data-expanded={more || undefined}>
          {nav.route.fromProfile && <button onClick={() => go('profile')}>{t('My profile')}</button>}
          {nav.route.page === 'table' && nav.route.fromHistory && (
            <button onClick={() => go('archive')}>{t('Match history')}</button>
          )}
          {!puzzle && <button data-review="board" onClick={() => { leave('board'); review.finalBoard() }}>{t('Final board')}</button>}
          {!available ? <DisabledButton label={replayLabel} reason={t('Replay expired')}>{replayLabel}</DisabledButton> :
          <button data-review="replay" disabled={pending(!canPlay)}
            onClick={() => { leave('replay'); review.replay(b.side) }}>
            {review.loading ? t('Loading…') : replayLabel}
          </button>}
          {puzzle ? <button className="primary" onClick={review.closeStats}>{t('Back to puzzle')}</button>
          : b.runId === 'lessons' ? (
            <>
              {fromBriefing && <button className={complete ? 'primary' : ''} onClick={() => go('camp')}>{t('Return to briefing')}</button>}
              {next && <button className={fromBriefing ? '' : 'primary ' + next.side} onClick={() => startLesson(next)}>
                {t(next.side === b.side ? 'Next' : next.side === 'corp' ? 'Switch to Corp' : 'Switch to Runner')} · {t(catalogKey(next.name))}
              </button>}
              {complete && !next && !fromBriefing && <button className="primary" onClick={() => go('camp')}>{t('Second Shift campaign')}</button>}
              {!win && lesson && (
                <button className={complete ? '' : 'primary'} onClick={() => startLesson(lesson)}>
                  {t('Retry lesson')}
                </button>
              )}
            </>
          ) : continueStory ? (
            <button className="primary" onClick={continueStory}>
              {t(win ? 'Continue story' : 'Back to briefing')}
            </button>
          ) : b.heist ? (
            <button className="primary runner" onClick={() => go('heist')}>{heistNext(b, heistCollection, t)}</button>
          ) : !b.room && nav.canSoloRematch(b) && (
            <button className="primary" disabled={pending(!online)} onClick={() => nav.soloRematch(b)}>{t('Rematch')}</button>
          )}
          {!puzzle && <>
            <div className="resultTalk" data-retry={!!continueStory && !win || undefined}>
              <TableTalk snap={snap} offline={!online}
                opponentOnline={room?.match === b.id ? room.seats[rival(b.side)]?.online : undefined} />
            </div>
            <button ref={toggle} className="moreActions" aria-label={t('More actions')} title={t('More actions')}
              aria-expanded={more} onClick={() => expand(!more)}>•••</button>
            {more && <>
              <span className="actionBreak" />
              {b.runId === 'lessons' && <button onClick={() => open('learn')}>{t('Back to lessons')}</button>}
              {available ? <ShareReplay game={b} disabled={pending(!online)} label />
                : b.level !== neuralLevel && <DisabledButton label={t('Share replay')} reason={t('Replay expired')}>{t('Share replay')}</DisabledButton>}
              <ReportButton open={() => open('report')} />
            </>}
          </>}
        </div>
      </article>
    </div>
  )
}

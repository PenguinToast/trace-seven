import { ArtworkContext, usePoolArtwork, useCardArt } from '../cards/artwork.ts'
import { Unavailable } from '../cards/Unavailable.tsx'
import { memo, useContext, useEffect, useInsertionEffect, useLayoutEffect, useRef, type CSSProperties } from 'react'
import { prepareRunTrails } from './trailCanvas.ts'
import { useLanguage } from '../i18n/language.tsx'
import { bindMotionText } from './motionText.ts'
import { sides } from '../../protocol.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { PublicPool } from './PublicPool.tsx'
import { VictoryPulse } from './effects.tsx'
import { MatchOpening } from './MatchOpening.tsx'
import { reframeBoard } from './focus.ts'
import { useChoiceEcho } from './choiceEcho.ts'
import { useLivePointers } from './livePointers.ts'
import { Arena, FarHand } from './Arena.tsx'
import { useOpponentHand } from './OpponentHand.tsx'
import { useHandMotion } from './motion.tsx'
import { ChoiceReader } from './ChoiceReader.tsx'
import { DecisionPanel } from './DecisionPanel.tsx'
import { Players } from './Players.tsx'
import { TablePreferences, TablePreferencesProvider } from './TablePreferences.tsx'
import { TableDialogs } from './TableDialogs.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { ChangeAnnouncement, useChangeFeedback } from './ChangeFeedback.tsx'
import { useTableShortcuts } from './useTableShortcuts.ts'
import { TableTip } from './TableTip.tsx'
import { useGameTip } from './useGameTip.ts'
import { ShortcutDialog } from './Shortcuts.tsx'
import { useTableControls, type TableProps } from './useTableControls.ts'
import { canBuffer } from './repeatAction.ts'
import { useShallowStable } from './useTableEvents.ts'
import './guide.css'
import './discard.css'
import '../cards/choices.css'

const Seats = memo(Players)
const Mat = memo(Arena)

export function Table(match: TableProps) {
  const formats = match.review?.playback?.tape.deckFormats ?? match.snap.brief.deckFormats
  const art = usePoolArtwork(formats?.corp, formats?.runner)
  const table = <ArtworkContext.Provider value={art}><TableView {...match} /></ArtworkContext.Provider>
  return useContext(TablePreferences) ? table : <TablePreferencesProvider>{table}</TablePreferencesProvider>
}

function TableView(match: TableProps) {
  const {
    snap: { brief: b },
    review,
    result,
  } = match
  const language = useLanguage()
  useInsertionEffect(() => bindMotionText(language), [language])
  const { t } = language
  const art = useCardArt()
  const controls = useTableControls(match)
  const keyboard = useTableShortcuts(match, controls)
  const gameTip = useGameTip(match, controls, keyboard)
  const { keyboardMove, motion, covered, decision, board } = controls
  const { matPool } = motion.frame
  useEffect(() => {
    if (!motion.hands.reduce) void prepareRunTrails()
  }, [b.id, motion.hands.reduce])
  const { v, guide, cancel } = board
  const lastTap = useRef<{ x: number; y: number; at: number; beforePaidRow?: boolean }>(undefined)
  const touchStart = useRef<{ x: number; y: number; at: number }>(undefined)
  useChoiceEcho(board, motion.table)
  useLivePointers(match, controls, motion.table)
  const lessonBoard = review ? undefined : match.snap.lessonBoard
  const opponent = useOpponentHand(motion.table, board, !lessonBoard && !match.editor, match.snap)
  useHandMotion(motion, board, opponent?.fit)
  const seats = useShallowStable({
    snap: match.snap, chapter: match.chapter, opponentOnline: match.opponentOnline,
    waiting: match.waiting, review, puzzle: match.puzzle,
  })
  const side = v.side
  const changes = useChangeFeedback(match, controls)
  useLayoutEffect(() => motion.plays.fit(), [motion.plays, v])
  const impact = motion.impact?.visible ? motion.impact : undefined
  const hit = impact?.hits.at(-1)
  useLayoutEffect(() => {
    reframeBoard()
    window.addEventListener('resize', reframeBoard)
    return () => window.removeEventListener('resize', reframeBoard)
  }, [b.id])
  return <Unavailable.Provider value={!review && !board.editor ? v.unavailable : undefined}>
    <div
      data-art-corp={art.corp} data-art-runner={art.runner}
      ref={motion.table}
      style={{
        '--opponent-row-inset': opponent?.rowInset ?? '0px',
        '--host-here': JSON.stringify(t('Host here')),
        '--read-card': JSON.stringify(t('Read') + ' '),
        '--goal-prefix': JSON.stringify(t('Goal') + ' & '),
        '--inactive': JSON.stringify(t('Off').toLocaleUpperCase(language.locale)),
        '--memory-full': JSON.stringify(t('Memory full')),
        '--memory-short': JSON.stringify(t('Full')),
        '--run-credit': JSON.stringify(t('Run').toLocaleUpperCase(language.locale)),
      } as CSSProperties}
      data-lesson={controls.lesson.scripted && !review && !v.winner ? b.lesson : undefined}
      data-independent={match.snap.independent && !review && !v.winner || undefined}
      data-topic={!guide?.back ? controls.lesson.instruction?.topic : undefined}
      data-intro-board={lessonBoard?.join(" ")}
      data-trace-bid={!!v.traceBid || undefined}
      data-reading={!!board.reading || undefined}
      data-opponent-hand={opponent?.kind}
      data-hand-grid={opponent?.grid || undefined}
      data-hand-tucks-log={opponent?.tuckLog || undefined}
      data-revision={b.revision}
      data-playback={!!review?.playback || undefined}
      data-seek={review && !review.playback?.forward || undefined}
      data-viewing={match.snap.perspective}
      data-phase={v.phase}
      data-damage={hit?.lethal ? hit.type : undefined}
      onPointerDownCapture={e => {
        keyboardMove.current = false
        // WebKit can move a synthesized click toward the new button's
        // center, even for two touches at exactly the same screen position.
        touchStart.current = e.pointerType === 'touch'
          ? { x: e.clientX, y: e.clientY, at: e.timeStamp } : undefined
      }}
      onPointerCancelCapture={() => { touchStart.current = undefined }}
      onClickCapture={e => {
        // Touch and replaced buttons can restart the browser's click count.
        // Don't let a burst spill into a new action at the same location.
        const previous = lastTap.current
        lastTap.current = undefined
        const touch = touchStart.current
        touchStart.current = undefined
        if (!e.detail || e.shiftKey || e.ctrlKey || !match.command || match.editor || review ||
            board.planning || guide || controls.lesson.scripted) return
        const button = (e.target as Element).closest('button')
        if (!button) return
        const key = button.dataset.action
        const action = key ? v.actions.find(a => a.key === key) : undefined
        const tap = touch && e.timeStamp - touch.at < 500
          ? touch : { x: e.clientX, y: e.clientY, at: e.timeStamp }
        if (previous && (!previous.beforePaidRow || action?.paidSub) &&
            tap.at - previous.at < 350 && Math.hypot(tap.x - previous.x, tap.y - previous.y) < 12 &&
            (!key || key !== board.repeatOffer?.key)) {
          lastTap.current = tap
          e.preventDefault()
          e.stopPropagation()
          return
        }
        if (action && (canBuffer(v, action) || action.paidSub)) lastTap.current = tap
        else if (button.hasAttribute('data-sub')) lastTap.current = { ...tap, beforePaidRow: true }
      }}
      className={'table ' + side + (review ? ' replay' : '') + (guide ? ' guided' : '')}
      onClick={(e) => {
        if (!(e.target as Element).closest('button,aside,dialog,.overlay,input,select')) cancel()
      }}
    >
      <span hidden data-motion-backs>
        {sides.map(side => <Sleeve key={side} side={side} back={board.cardBacks?.[side]} />)}
      </span>
      {(!match.boundary || review) && <VictoryPulse view={v} choices={match.snap.cardAnimations} timeline={motion.timeline} />}
      <div className="tableEffects" data-motion-layer>
        {!covered && <DamageFeedback impact={impact} />}
        {!covered && matPool && <PublicPool key={motion.timeline + '/' + matPool.step}
          batches={matPool.batches} play={matPool.play} inPicker={!!controls.picker.picking} />}
      </div>
      <ChangeAnnouncement changes={changes} />
      <Seats controls={board} match={seats} hitRevision={impact?.revision} hitType={hit?.type} covered={covered} />
      {board.reading && <ChoiceReader key={board.reading.uid} face={board.reading} board={board} close={controls.back} />}
      <FarHand value={opponent?.hand}>
        <Mat intro={lessonBoard} controls={board} stage={decision.stage} covered={covered} />
      </FarHand>
      {match.editor?.panel ?? <DecisionPanel keyboard={keyboard} match={match} controls={controls} changes={changes} />}
      {controls.popup === 'shortcuts' && <ShortcutDialog keyboard={keyboard} close={() => board.open('')} />}
      <TableDialogs changes={changes} match={match} controls={controls} keyboard={keyboard} />
      {gameTip && <TableTip tip={gameTip} controls={controls} open={match.openTips} />}
      {!review && !b.winner && match.boundary?.animate && (
        <MatchOpening snap={match.snap} chapter={match.chapter} boundary={match.boundary} />
      )}
      {!review && result}
    </div>
  </Unavailable.Provider>
}

import { useLayoutEffect } from 'react'
import { sides } from '../../protocol.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { VictoryPulse } from './effects.tsx'
import { MatchOpening } from './MatchOpening.tsx'
import { reframeBoard } from './focus.ts'
import { useChoiceEcho } from './choiceEcho.ts'
import { Arena } from './Arena.tsx'
import { DecisionPanel } from './DecisionPanel.tsx'
import { Players } from './Players.tsx'
import { TableDialogs } from './TableDialogs.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { useChangeFeedback } from './ChangeFeedback.tsx'
import { useTableShortcuts } from './useTableShortcuts.ts'
import { ShortcutDialog } from './Shortcuts.tsx'
import { useTableControls, type TableProps } from './useTableControls.ts'
import './guide.css'
import './discard.css'
import '../cards/choices.css'

export function Table(match: TableProps) {
  const {
    snap: { brief: b },
    review,
    result,
  } = match
  const controls = useTableControls(match)
  const keyboard = useTableShortcuts(match, controls)
  const { keyboardMove, motion, covered, decision, board } = controls
  const { v, guide, cancel } = board
  useChoiceEcho(board, motion.table)
  const lessonBoard = review ? undefined : match.snap.lessonBoard
  const side = v.side
  const changes = useChangeFeedback(match.snap, motion, review?.playback)
  useLayoutEffect(() => motion.plays.fit(), [motion.plays, v])
  const impact = motion.impact?.visible ? motion.impact : undefined
  useLayoutEffect(() => {
    reframeBoard()
    window.addEventListener('resize', reframeBoard)
    return () => window.removeEventListener('resize', reframeBoard)
  }, [b.id])
  return (
    <div
      ref={motion.table}
      data-lesson={controls.lesson.scripted && !review && !v.winner ? b.lesson : undefined}
      data-independent={match.snap.independent && !review && !v.winner || undefined}
      data-topic={!guide?.back ? controls.lesson.instruction?.topic : undefined}
      data-intro-board={lessonBoard?.join(" ")}
      data-revision={b.revision}
      data-playback={!!review?.playback || undefined}
      data-seek={review && !review.playback?.forward || undefined}
      data-viewing={match.snap.perspective}
      data-phase={v.phase}
      data-damage={impact?.hits.at(-1)?.type}
      onPointerDownCapture={() => {
        keyboardMove.current = false
      }}
      className={'table ' + side + (review ? ' replay' : '') + (guide ? ' guided' : '')}
      onClick={(e) => {
        if (!(e.target as Element).closest('button,aside,dialog,.overlay,input,select')) cancel()
      }}
    >
      <span hidden data-motion-backs>
        {sides.map(side => <Sleeve key={side} side={side} back={board.cardBacks?.[side]} />)}
      </span>
      {(!match.boundary || review) && <VictoryPulse view={v} timeline={motion.timeline} />}
      {!covered && <DamageFeedback impact={impact} />}
      <Players changes={changes} controls={board} match={match} hitRevision={impact?.revision} covered={covered} />
      <Arena intro={lessonBoard} controls={board} stage={decision.stage} covered={covered} />
      <DecisionPanel keyboard={keyboard} match={match} controls={controls} changes={changes} />
      {controls.popup === 'shortcuts' && <ShortcutDialog keyboard={keyboard} close={() => board.open('')} />}
      <TableDialogs changes={changes} match={match} controls={controls} keyboard={keyboard} />
      {!review && !b.winner && match.boundary?.animate && (
        <MatchOpening snap={match.snap} chapter={match.chapter} boundary={match.boundary} />
      )}
      {!review && result}
    </div>
  )
}

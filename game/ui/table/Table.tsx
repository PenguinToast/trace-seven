import { useLayoutEffect } from 'react'
import { VictoryPulse } from './effects.tsx'
import { reframeBoard } from './focus.ts'
import { BoardTour, useBoardTour } from './BoardTour.tsx'
import { Arena } from './Arena.tsx'
import { DecisionPanel } from './DecisionPanel.tsx'
import { Players } from './Players.tsx'
import { TableDialogs } from './TableDialogs.tsx'
import { DamageFeedback } from './DamageFeedback.tsx'
import { useChangeFeedback } from './ChangeFeedback.tsx'
import { fitFlash, TableFlash } from './motion.tsx'
import { useTableControls, type TableProps } from './useTableControls.ts'
import './guide.css'
import './discard.css'

export function Table(match: TableProps) {
  const {
    snap: { brief: b },
    review,
    result,
  } = match
  const controls = useTableControls(match)
  const { keyboardMove, motion, covered, decision, board } = controls
  const { v, guide, cancel, open } = board
  const side = v.side
  const { tour, restart } = useBoardTour(match)
  const changes = useChangeFeedback(match.snap, motion.counters, match.logReplay)
  useLayoutEffect(() => { if (motion.flash) fitFlash() }, [motion.flash, v])
  const impact = !review && motion.impact?.visible ? motion.impact : undefined
  useLayoutEffect(() => {
    reframeBoard()
    window.addEventListener('resize', reframeBoard)
    return () => window.removeEventListener('resize', reframeBoard)
  }, [b.id])
  return (
    <div
      data-tour={tour?.stop}
      data-revision={b.revision}
      data-phase={v.phase}
      data-damage={impact?.hits.at(-1)?.type}
      onClickCapture={motion.flash ? motion.clearFlash : undefined}
      onPointerDownCapture={() => {
        keyboardMove.current = false
      }}
      className={'table ' + side + (review ? ' replay' : '') + (guide ? ' guided' : '')}
      onClick={(e) => {
        if (!(e.target as Element).closest('button,aside,dialog,.overlay,input,select')) cancel()
      }}
    >
      <VictoryPulse view={v} />
      {!review && <TableFlash motion={motion} />}
      {!covered && <DamageFeedback impact={impact} />}
      <Players changes={changes} controls={board} match={match} covered={covered || !!tour} hitRevision={impact?.revision} />
      <Arena controls={board} stage={decision.stage} covered={covered} tour={tour} />
      {tour
        ? <BoardTour view={v} tour={tour} />
        : <DecisionPanel match={match} controls={controls} restartTour={restart} />}
      <TableDialogs changes={changes} match={match} controls={controls} />
      {review ? (
        <div className="scrub" role="group" aria-label="Match review">
          {review}
          <button aria-haspopup="dialog" onClick={() => open('log')}>
            Match log
          </button>
        </div>
      ) : (
        result
      )}
    </div>
  )
}

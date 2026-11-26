import { useLayoutEffect } from 'react'
import { Circuit } from './effects.tsx'
import { reframeBoard } from './focus.ts'
import { Arena } from './Arena.tsx'
import { DecisionPanel } from './DecisionPanel.tsx'
import { Players } from './Players.tsx'
import { TableDialogs } from './TableDialogs.tsx'
import { TableFlash } from './motion.tsx'
import { useTableControls, type TableProps } from './useTableControls.ts'
import './guide.css'
import './discard.css'

export { Guide } from './Guide.tsx'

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
  useLayoutEffect(() => {
    reframeBoard()
    window.addEventListener('resize', reframeBoard)
    return () => window.removeEventListener('resize', reframeBoard)
  }, [b.id])
  return (
    <div
      data-revision={b.revision}
      data-phase={v.phase}
      onPointerDownCapture={() => {
        keyboardMove.current = false
      }}
      className={'table ' + side + (review ? ' replay' : '') + (guide ? ' guided' : '')}
      onClick={(e) => {
        if (!(e.target as Element).closest('button,aside,dialog,.overlay,input,select')) cancel()
      }}
    >
      <Circuit view={v} />
      {!review && <TableFlash motion={motion} />}
      <Players controls={board} match={match} covered={covered} />
      <Arena controls={board} stage={decision.stage} covered={covered} />
      <DecisionPanel match={match} controls={controls} />
      <TableDialogs match={match} controls={controls} />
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

import { useLayoutEffect, useRef, useState } from 'react'
import type { Face, Side } from '../../types.ts'
import { rival } from '../../protocol.ts'
import { Glyph } from '../icons.tsx'
import { Readout } from './Readout.tsx'
import { BoardCard } from './BoardCard.tsx'
import type { BoardControls } from './useTableControls.ts'
import './scoreArea.css'

// Spend only the spare vertical room in the player rail. Measure the
// identities, turn/mission and resources after fonts and counters settle.
export function useScoreSpace({ v, actions, chosen }: BoardControls) {
  const rail = useRef<HTMLElement>(null)
  const [slots, fit] = useState(0)
  const hasCards = !!(v.corp.scored.length || v.runner.scored.length)
  useLayoutEffect(() => {
    const el = rail.current
    if (!el || !hasCards) return
    const measure = () => {
      const css = getComputedStyle(el)
      if (css.display !== 'flex') return fit(Number(css.getPropertyValue('--tablet-scores')))
      let spare = el.clientHeight - parseFloat(css.rowGap) * 2
      for (const part of el.children) {
        spare -= part.getBoundingClientRect().height
        spare += part.querySelector('.scoreTray')?.getBoundingClientRect().height ?? 0
      }
      const step = parseFloat(css.getPropertyValue('--score-step'))
      fit(Math.max(0, Math.floor((spare - 4) / step)))
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    for (const part of el.children) observer.observe(part)
    return () => observer.disconnect()
  }, [hasCards, !!v.mission])

  // Share room between seats. Keep actionable cards and counters in view
  // first, but do not rearrange cards in a tray when priority changes.
  const ready = new Set(actions.filter((a) => a.card && !a.secondary).map((a) => a.card!))
  const mine = v[v.side].scored,
    theirs = v[rival(v.side)].scored
  const candidates: Face[] = []
  for (let i = 0; i < Math.max(mine.length, theirs.length); i++) {
    if (mine[i]) candidates.push(mine[i])
    if (theirs[i]) candidates.push(theirs[i])
  }
  const priority = (f: Face) =>
    f === chosen ? 3 : ready.has(f.uid) ? 2 : Object.values(f.counters ?? {}).some((n) => n > 0) ? 1 : 0
  const visible = new Set(candidates.sort((a, b) => priority(b) - priority(a)).slice(0, slots))
  return { rail, visible, ready }
}

type Props = { side: Side; controls: BoardControls; scores: ReturnType<typeof useScoreSpace> }

export function ScoreArea({ side, controls, scores }: Props) {
  const p = controls.v[side]
  const rows = p.scored.filter((f) => scores.visible.has(f))
  const more = p.scored.length - rows.length
  const hasPlay = p.scored.some((f) => !scores.visible.has(f) && scores.ready.has(f.uid))
  const label = (side === 'corp' ? 'Corp' : 'Runner') + ' score area'
  const hint = 'Open ' + label + (hasPlay ? ' · Play available' : '')
  return (
    <>
      <Readout
        icon="points"
        className={'track bare' + (hasPlay ? ' scoreReady' : '')}
        aria-label={hint + ' · ' + p.points + ' of ' + p.goal + ' agenda points'}
        label={p.points + ' of ' + p.goal + ' agenda points'}
        help={'The ' + (side === 'corp' ? 'Corp scores' : 'Runner steals') +
          ' agendas. Reach ' + p.goal + ' points to win. Open the score area to read these cards and use any available abilities.'}
        open={() => controls.inspect({ title: label, faces: p.scored })}
      >
        <span>
          {Array.from({ length: p.goal }, (_, i) => (
            <i className={i < p.points ? 'point' : ''} key={i} />
          ))}
        </span>
        <strong><Glyph name="points" />{p.points}/{p.goal}</strong>
        {hasPlay ? <b>Ready</b> : more > 0 && rows.length > 0 ? <b>{more} more</b> : null}
      </Readout>
      {!!rows.length && (
        <div className="scoreTray" role="group" aria-label={label}>
          {rows.map((f) => (
            <BoardCard key={f.uid} face={f} controls={controls} scoreRow />
          ))}
        </div>
      )}
    </>
  )
}

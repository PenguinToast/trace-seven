import { display } from '../i18n/slots.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Component, memo, useLayoutEffect, useRef, useState } from 'react'
import type { Side, View } from '../../types.ts'
import { captureScoreHosts } from './hostMotion.ts'
import { eventRewind } from '../../engine/eventWindow.ts'
import { ScorePips } from '../icons.tsx'
import { Readout } from './Readout.tsx'
import { BoardCard } from './BoardCard.tsx'
import { scoreOrder } from './scoreOrder.ts'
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

  const ready = new Set(actions.filter((a) => a.card && !a.secondary).map((a) => a.card!))
  return { rail, ready, ...scoreOrder(v, slots, ready, chosen) }
}

type ScoreButtonProps = {
  side: Side
  points: number
  goal: number
  more: number
  hasPlay: boolean
  open: (side: Side) => void
}

const ScoreButton = memo(function ScoreButton({ side, points, goal, more, hasPlay, open }: ScoreButtonProps) {
  const { t } = useLanguage()
  const hint = t(side === 'corp' ? 'Open Corp score area' : 'Open Runner score area') +
    (hasPlay ? ' ' + t('· Play available') : '')
  return (
    <Readout
      icon="points"
      className={'track bare' + (hasPlay ? ' scoreReady' : '')}
      aria-label={t('{0} · {1} of {2} agenda points', { 0: display(hint), 1: points, 2: goal })}
      localizedLabel label={t('{0} of {1} agenda points', { 0: points, 1: goal })}
      help={<>{t('The {0} agendas. Reach {1} points to win. Open to read cards or use abilities.', {
        0: t(side === 'corp' ? 'Corp scores' : 'Runner steals'), 1: goal,
      })}</>}
      open={() => open(side)}
    >
      <ScorePips points={points} goal={goal} />
      {hasPlay ? <b>{t('Ready')}</b> : more > 0 ? <b>{more} {t('more')}</b> : null}
    </Readout>
  )
})

type Props = Pick<ScoreButtonProps, 'side' | 'open'> & { controls: BoardControls; scores: ReturnType<typeof useScoreSpace> }

type Capture = { side: Side; view: View; timeline: string }
class ScoreCapture extends Component<Capture> {
  shouldComponentUpdate(next: Capture) {
    const scored = this.props.view[this.props.side].scored
    return scored !== next.view[next.side].scored &&
      (!!this.props.view.runSource || scored.some(f => f.hosted?.length))
  }
  getSnapshotBeforeUpdate(previous: Capture) {
    const { view, side, timeline } = this.props
    if (previous.view !== view && previous.timeline === timeline && previous.side === side &&
        !eventRewind(previous.view, view) && !document.documentElement.classList.contains('still'))
      captureScoreHosts(previous.view, view, side)
    return null
  }
  componentDidUpdate() {}
  render() { return null }
}

export function ScoreArea({ side, controls, scores, open }: Props) {
  const { t } = useLanguage()
  const p = controls.v[side]
  const pile = scores.piles[side]
  const rows = pile.filter((f) => scores.visible.has(f))
  const more = pile.length - rows.length
  const hasPlay = pile.some((f) => !scores.visible.has(f) && scores.ready.has(f.uid))
  const label = side === 'corp' ? 'Corp score area' : 'Runner score area'
  return (
    <>
      <ScoreCapture side={side} view={controls.v} timeline={controls.timeline} />
      <ScoreButton side={side} points={p.points} goal={p.goal} more={rows.length ? more : 0} hasPlay={hasPlay} open={open} />
      {!!rows.length && (
        <div className="scoreTray" role="group" aria-label={t(label)}>
          {rows.map((f) => (
            <BoardCard key={f.uid} face={f} controls={controls} scoreRow />
          ))}
        </div>
      )}
    </>
  )
}

import { useLayoutEffect, useMemo, useState } from 'react'
import { cards } from '../../catalog.ts'
import { creditMessage, serverName } from '../../engine/messages.ts'
import { sides, type Tape } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import type { AgendaMoment } from './matchStats.ts'
import { Readout } from './Readout.tsx'
import { replayCaption, replayMove } from './ReplayMoves.tsx'
import { useCreditZoom, type TimelinePosition } from './useCreditZoom.ts'
export type { TimelinePosition } from './useCreditZoom.ts'

export function AgendaRow({ moment, winning, replay }: { moment: AgendaMoment; winning: boolean; replay: (step: number) => void }) {
  const { t, title, translate } = useLanguage()
  const cardArt = useCardArt()
  const { side, turn, points, id, step, server } = moment
  const action = side === 'corp' ? winning ? 'Winning score' : 'Scored' : winning ? 'Winning steal' : 'Stolen'
  return <button className={'statAgenda ' + side} data-step={step} title={title({ id })} onClick={() => replay(step)}>
    {cards[id] && <img alt="" src={cardArt(cards[id].art)} />}
    <span><b>{[t('Turn') + ' ' + turn, t(action), server && translate(serverName(server))].filter(Boolean).join(' · ')}</b>
      <strong>{title({ id })}</strong></span>
    {points !== undefined && <b>{points > 0 ? '+' : ''}{points}</b>}
    <Glyph name="play" /><span className="srOnly">{t('Replay this move')}</span>
  </button>
}

// One horizontal unit per playback move. Keep every observed change and
// reuse the same paths while panning instead of rebuilding them per gesture.
function balances(views: View[]) {
  const high = views.reduce((n, v) => Math.max(n, v.corp.credits, v.runner.credits), 2)
  const ceiling = Math.ceil(high / 2) * 2
  const lines = sides.map(side => {
    let path = 'M0 ' + (ceiling - views[0][side].credits)
    for (let i = 1; i < views.length; i++) {
      const n = views[i][side].credits
      if (n !== views[i - 1][side].credits) path += 'H' + i + 'V' + (ceiling - n)
    }
    return path + 'H' + (views.length - 1)
  })
  return { ceiling, lines }
}

// Nearby awards get separate lanes. If even one lane is crowded, move
// the label just enough to fit and keep its stem on the exact decision.
function flags(agendas: AgendaMoment[], width: number, last: number, start: number, end: number) {
  const gap = 34, capacity = 1 + Math.floor(width / gap)
  const crowded = agendas.some((a, i) => i && (a.step - agendas[i - 1].step) * width < last * gap)
  const rows = agendas.length ? Math.max(crowded ? 2 : 1, Math.ceil(agendas.length / capacity)) : 0
  const visible = agendas.map((a, i) => ({ a, i })).filter(({ a }) => a.step >= start && a.step <= end)
  const min = Array<number>(rows).fill(0)
  const pins = visible.map(({ a, i }, j) => {
    const row = i % rows
    const x = width * (a.step - start) / (end - start || 1)
    const remaining = Math.floor((visible.length - j - 1) / rows)
    const left = Math.min(width - remaining * gap, Math.max(min[row], x))
    min[row] = left + gap
    return { a, i, x, left, top: row * 28 }
  })
  return { pins, height: rows * 28 }
}

const pointsLabel = (n: number | undefined) => n === undefined ? '◆' : (n > 0 ? '+' : '') + n

export function CreditTimeline({ tape, agendas, winning, position, choose, replay }: {
  tape: Tape; agendas: AgendaMoment[]; winning?: AgendaMoment
  position?: TimelinePosition; choose: (position: TimelinePosition) => void; replay: (step: number) => void
}) {
  const language = useLanguage()
  const { t, translate, title } = language
  const { views } = tape
  const last = views.length - 1
  const p = position ?? { step: last, start: 0, end: last }
  const { step, start, end, award = agendas.findLast(a => a.step === step) } = p
  const { plot, scale, events, zoomed, reset, range, seek, key } = useCreditZoom(p, last, agendas, choose)
  const [width, measure] = useState(240)
  useLayoutEffect(() => {
    const el = scale.current!
    const resize = () => measure(Math.max(1, el.clientWidth))
    resize()
    const observer = new ResizeObserver(resize)
    observer.observe(el)
    return () => observer.disconnect()
  }, [scale])
  const { ceiling, lines } = useMemo(() => balances(views), [views])
  const { pins, height } = flags(agendas, width, last, start, end)
  const span = end - start || 1
  const x = (n: number) => 100 * (n - start) / span + '%'
  const y = (n: number) => 100 * (1 - n / ceiling) + '%'
  const view = views[step], move = replayMove(tape, step)
  const moveName = (n: number) => t('Move {n}', { n })
  const stamp = [translate(move.groupMessage), move.actor && t(sideName(move.actor)), moveName(step)].filter(Boolean).join(' · ')
  const caption = replayCaption(move, language)
  const flagLabel = (a: AgendaMoment) => [t('Turn') + ' ' + a.turn, t(a.side === 'corp' ? 'Scored' : 'Stolen'),
    title({ id: a.id }), a.points !== undefined ? pointsLabel(a.points) : ''].filter(Boolean).join(' · ')
  const pools = sides.map(s => t(sideName(s)) + ' ' + translate(creditMessage(view[s].credits)))
  const hint = t('Scroll or pinch to zoom. Drag to pan when zoomed in. Select a flag to see the agenda.') +
    ' ' + t('Drag across the axis to zoom in.')
  const keys = t('Use the arrow keys to select a move. Hold Shift to jump between agendas. Press + or − to zoom and 0 to reset.')
  const lo = Math.ceil(start), hi = Math.floor(end)
  const ticks = hi === lo ? [lo] : width >= 300 && hi - lo >= 5 ? [lo, Math.round((lo + hi) / 2), hi] : [lo, hi]
  const axis = (i: number) => !i ? t('Opening') : zoomed || !views[i].turn ? moveName(i) : t('Turn') + ' ' + views[i].turn
  return <section className="creditTimeline">
    {award ? <AgendaRow moment={award} winning={award === winning} replay={replay} />
      : <button className={'statAgenda ' + (move.actor ?? view.active)} data-step={step}
        title={caption} onClick={() => replay(step)}>
        <span><b>{stamp}</b><strong>{caption}</strong></span>
        <Glyph name="play" /><span className="srOnly">{t('Replay this move')}</span>
      </button>}
    <div className="creditHeading">
      <Readout className="bare" label="Credit pools" help={<>{hint} {keys}</>}>
        {t('Credit pools')} <Glyph name="info" />
      </Readout>
      {zoomed && <button className="bare resetZoom" onClick={reset} title={t('Reset zoom')} aria-label={t('Reset zoom')}>
        <Glyph name="undo" />{+(last / span).toFixed(1)}×
      </button>}
      <div className="creditKey">{sides.map(s =>
        <b className={s} key={s}>{t(sideName(s))} {view[s].credits}₡</b>
      )}</div>
    </div>
    <div className="creditPlot" ref={plot} {...events} data-start={start} data-end={end} data-zoomed={zoomed || undefined}>
      <div role="slider" tabIndex={0} aria-label={t('Credit pools')} aria-description={keys}
        aria-valuemin={0} aria-valuemax={last} aria-valuenow={step}
        aria-valuetext={[award ? flagLabel(award) : stamp, ...pools].join(' · ')}
        onKeyDown={e => key(e, () => replay(step))} />
      <div className="creditScale" ref={scale}>
        {!!height && <div className="agendaFlags" style={{ height }} role="group" aria-label={t('Agenda points')}>
          <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" height={height} aria-hidden="true">
            {pins.map(f => <line key={f.i} className={f.a.side} x1={f.left} y1={f.top + 16} x2={f.x} y2={height} />)}
          </svg>
          {pins.map(({ a, i, left, top }) => <button key={i} className={a.side} data-award={i} data-flag={a.step}
            style={{ left: 100 * left / width + '%', top }} aria-pressed={a === award} aria-label={flagLabel(a)} title={flagLabel(a)}
            onClick={() => seek(a.step, a)}><b>{pointsLabel(a.points)}</b></button>)}
        </div>}
        <div className="creditLines" aria-hidden="true">
          {[0, ceiling / 2, ceiling].map(v =>
            <div className="creditTick" key={v} style={{ top: y(v) }}><span>{v}</span></div>)}
          <svg viewBox={start + ' 0 ' + span + ' ' + ceiling} preserveAspectRatio="none">
            {sides.map((s, n) => <path key={s} className={s} d={lines[n]}
              vectorEffect="non-scaling-stroke" fill="none" />)}
          </svg>
          {pins.map(({ a, i }) => <i key={i} className={'agendaStem ' + a.side}
            style={{ left: x(a.step), height: y(views[a.step][a.side].credits) }} />)}
          <div className="creditCursor" style={{ left: x(step) }}>
            {sides.map(s => <i key={s} className={s} style={{ top: y(view[s].credits) }} />)}
          </div>
        </div>
        <div className="creditAxis" aria-hidden="true">
          {ticks.map(i => <span key={i} style={{ left: i === lo ? 0 : i === hi ? '100%' : x(i) }}>{axis(i)}</span>)}
        </div>
        {range && <div className="creditRange" style={{ left: 100 * range[0] + '%', right: 100 * (1 - range[1]) + '%' }} />}
      </div>
    </div>
  </section>
}

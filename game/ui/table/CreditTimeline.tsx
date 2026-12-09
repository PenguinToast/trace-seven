import { useMemo } from 'react'
import { creditMessage } from '../../engine/messages.ts'
import { sides } from '../../protocol.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import type { TurnSample } from './matchStats.ts'

// Coordinates are percentages. The axes, cursor and point symbols stay
// at text size even on a narrow phone or after rotation.
function creditLines(samples: TurnSample[]) {
  const max = samples.reduce((m, s) => Math.max(m, s.credits.corp, s.credits.runner), 2)
  const ceiling = Math.ceil(max / 2) * 2
  const x = (n: number) => 100 * n / Math.max(1, samples.length - 1)
  const y = (credits: number) => 100 * (1 - credits / ceiling)
  const lines = sides.map(side => samples.map((s, i) => x(i) + ',' + y(s.credits[side])).join(' '))
  return { ceiling, x, y, lines }
}

export function CreditTimeline({ samples, index, choose, replay }: {
  samples: TurnSample[]; index: number; choose: (index: number) => void; replay: (step: number) => void
}) {
  const { t, translate } = useLanguage()
  const { ceiling, x, y, lines } = useMemo(() => creditLines(samples), [samples])
  const last = samples.length - 1
  const { turn, side, credits, step } = samples[index]
  const stamp = !index ? t('Opening') : !turn ? t('Result') : t('Turn') + ' ' + turn + ' · ' + t(sideName(side))
  const label = t('Credit pool by turn')
  const balances = sides.map(s => t(sideName(s)) + ' ' + translate(creditMessage(credits[s])))
  const ticks = last >= 8 ? [0, Math.round(last / 2), last] : last ? [0, last] : [0]
  return <section className="creditTimeline">
    <div className="creditHeading">
      <h3>{t('Credit pool at turn end')}</h3>
      <div className="creditKey">{sides.map(s =>
        <b className={s} key={s}>{t(sideName(s))} {credits[s]}₡</b>
      )}</div>
    </div>
    <div className="creditPlot">
      <div aria-hidden="true">
        {[0, ceiling / 2, ceiling].map(v =>
          <div className="creditTick" key={v} style={{ top: y(v) + '%' }}><span>{v}</span></div>)}
        {ticks.map(i => <span className="creditTickX" key={i} style={{ left: x(i) + '%' }}>{samples[i].turn}</span>)}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none">
          {sides.map((s, n) => <polyline key={s} className={s} points={lines[n]}
            vectorEffect="non-scaling-stroke" fill="none" />)}
        </svg>
        <div className="creditCursor" style={{ left: x(index) + '%' }}>
          {sides.map(s => <i key={s} className={s} style={{ top: y(credits[s]) + '%' }} />)}
        </div>
      </div>
      <input type="range" min={0} max={last} value={index} disabled={!last}
        aria-label={label} aria-valuetext={[stamp, ...balances].join(' · ')}
        onChange={e => choose(+e.target.value)} />
    </div>
    <div className="creditSeek">
      <button className="bare" aria-label={t('Previous turn')} disabled={!index} onClick={() => choose(index - 1)}>
        <Glyph name="previous" />
      </button>
      <button data-step={step} onClick={() => replay(step)} title={t('Replay this move')} aria-label={t('Replay this move')}>
        <span aria-live="polite">{stamp}<span className="srOnly"> · {balances.join(' · ')}</span></span>
        <Glyph name="play" />
      </button>
      <button className="bare" aria-label={t('Next turn')} disabled={index === last} onClick={() => choose(index + 1)}>
        <Glyph name="chevron" />
      </button>
    </div>
  </section>
}

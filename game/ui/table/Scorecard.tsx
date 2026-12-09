import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { winCondition } from '../../outcomes.ts'
import { sides } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { identityArt } from './boundaryArt.ts'
import { AgendaRow, CreditTimeline, type TimelinePosition } from './CreditTimeline.tsx'
import { matchStats, type MatchStats } from './matchStats.ts'
import { Readout } from './Readout.tsx'
import type { MatchReview } from './Review.tsx'
import './scorecard.css'

function ScoreHeader({ view }: { view: View }) {
  const { t, title } = useLanguage()
  const cardArt = useCardArt()
  return <>
    <header>
      <h2>{t(view.winner === view.side ? 'Victory' : 'Defeat')}</h2>
      <span>{[t(view.winner === 'corp' ? 'Corp wins' : 'Runner wins'),
        view.reason && t(view.reason.split(' · ')[0]), view.turn > 0 && t('Turn') + ' ' + view.turn].filter(Boolean).join(' · ')}</span>
    </header>
    <div className="statScore" role="group" aria-label={t('Agenda points')}>
      {sides.map(side => {
        const face = view[side].identity
        return <div key={side} className={side}>
          <img alt="" src={identityArt(face, cardArt)} />
          <span>{t(sideName(side))}<strong>{identityName(title(face))}</strong></span>
          <b>{view[side].points}</b>
        </div>
      })}
    </div>
  </>
}

function Runs({ stats: { runs, successfulRuns, fired, broken } }: { stats: MatchStats }) {
  const { t, phrase } = useLanguage()
  if (runs === undefined || successfulRuns === undefined) return null
  return <div className="statEncounters">
    <div className="statRuns runner">
      <h3>{t('Successful runs')}</h3>
      <strong><b>{successfulRuns}</b> / {runs}</strong>
      <span aria-hidden="true" className="runMeter" style={runs > 1 && runs <= 24
        ? { maskImage: 'repeating-linear-gradient(90deg, black 0 calc(' + 100 / runs + '% - 2px), transparent 0 ' + 100 / runs + '%)' } : undefined}>
        <i style={{ width: (runs ? 100 * successfulRuns / runs : 0) + '%' }} />
      </span>
    </div>
    <div className="statSubs">
      <h3>{t('Subroutines')}</h3>
      <span className="corp"><b>{fired}</b>{phrase('Fired', 'Fired subroutines')}</span>
      <span className="runner"><b>{broken}</b>{phrase('Broken', 'Broken subroutines')}</span>
    </div>
  </div>
}

const captions = {
  agendas: 'Agendas', draws: 'Cards drawn', installs: 'Cards installed', plays: 'Operations / events',
  spent: 'Credits spent', nonPool: 'Paid outside the pool',
  basicCredit: 'Clicks for 1 credit', basicDraw: 'Clicks to draw',
} as const

function Totals({ stats, rows }: { stats: MatchStats; rows: (keyof typeof captions)[] }) {
  const { t } = useLanguage()
  return <dl className="statTotals">
    {rows.map(k => {
      const { corp, runner } = stats
      if (corp[k] === undefined && runner[k] === undefined) return null
      const max = Math.max(1, corp[k] ?? 0, runner[k] ?? 0)
      return <div key={k}>
        <dt>{k === 'spent' ? <Readout label="Credits spent" className="bare"
          help="Counts payments from the credit pool, cards and temporary run credits. Lost and expired credits don’t count.">
          {t('Credits spent')} <Glyph name="info" />
        </Readout> : t(captions[k])}</dt>
        {sides.map(side => <dd key={side} className={side}>
          <span className="srOnly">{t(sideName(side))} </span>
          <b>{stats[side][k] ?? <span aria-label={t('Unavailable')} title={t('Unavailable')}>—</span>}</b>
          <span className="statBar"><i style={{ width: 100 * (stats[side][k] ?? 0) / max + '%' }} /></span>
        </dd>)}
      </div>
    })}
  </dl>
}

const tabs = ['Totals', 'Economy'] as const

export function Scorecard({ view, review, online }: { view: View; review: MatchReview; online: boolean }) {
  const { t } = useLanguage()
  const [tab, select] = useState<typeof tabs[number]>('Totals')
  const [position, choose] = useState<TimelinePosition>()
  const pane = useRef<HTMLDivElement>(null)
  const from = useRef<number>(undefined)
  const { file, error } = review.stats!
  const stats = useMemo(() => file && matchStats(file.tape), [file])
  function replay(step: number) {
    from.current = step
    review.replayStat(step)
  }
  useLayoutEffect(() => {
    if (review.active || from.current === undefined) return
    pane.current?.querySelector<HTMLButtonElement>('[data-step="' + from.current + '"]')?.focus()
  }, [review.active])
  if (review.active) return null
  const last = stats?.agendas.at(-1)
  const winning = winCondition(view) === 'points' && last?.side === view.winner &&
    last?.id === view.agendaWin?.source ? last : undefined
  return <Modal label={t('Stats')} close={review.closeStats}>
    <div className={'matchStats ' + view.winner} ref={pane} data-economy={tab === 'Economy' || undefined}>
      <ScoreHeader view={view} />
      {!stats ? error ? <div role="alert"><p>{t(error)}</p>
        <button onClick={review.openStats} disabled={!online}>{t('Retry')}</button></div>
        : <p role="status">{t(file ? 'Stats unavailable for this recording.' : 'Loading…')}</p> : <>
        <div className="compactScore">
          <strong>{t(view.winner === view.side ? 'Victory' : 'Defeat')}</strong>
          {sides.map(s => <b key={s} className={s}>{t(sideName(s))} {view[s].points}</b>)}
        </div>
        <div className="statTabs" role="group" aria-label={t('Stats')}>
          {tabs.map(name => <button key={name} aria-pressed={name === tab}
            onClick={() => select(name)}>{t(name)}</button>)}
        </div>
        {stats.runs === undefined && <p>{t('Some totals are unavailable for this recording.')}</p>}
        {tab === 'Totals' && <>
          <Runs stats={stats} />
          <Totals stats={stats} rows={stats.runs === undefined ? ['basicCredit', 'basicDraw'] : ['agendas', 'draws', 'installs', 'plays', 'spent']} />
          {winning && <AgendaRow moment={winning} winning replay={replay} />}
        </>}
        {tab === 'Economy' && file && <div className="economyStats">
          <CreditTimeline tape={file.tape} agendas={stats.agendas} winning={winning}
            position={position} choose={choose} replay={replay} />
          <div className="economyTotals">
            <div className="statSeats">{sides.map(s => <b key={s} className={s}>{t(sideName(s))}</b>)}</div>
            <Totals stats={stats} rows={['spent', 'nonPool', 'basicCredit', 'basicDraw']} />
          </div>
        </div>}
      </>}
    </div>
  </Modal>
}

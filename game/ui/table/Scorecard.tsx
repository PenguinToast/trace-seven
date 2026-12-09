import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cards } from '../../catalog.ts'
import { serverName } from '../../engine/messages.ts'
import { winCondition } from '../../outcomes.ts'
import { sides } from '../../protocol.ts'
import type { Side, View } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { identityArt } from './boundaryArt.ts'
import { CreditTimeline } from './CreditTimeline.tsx'
import { matchStats, type AgendaMoment, type MatchStats } from './matchStats.ts'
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
  spent: 'Credits spent', nonPool: 'Paid outside the pool', peakCredits: 'Peak credit pool',
} as const

function Totals({ stats, rows }: { stats: MatchStats; rows: (keyof typeof captions)[] }) {
  const { t } = useLanguage()
  return <dl className="statTotals">
    {rows.map(k => {
      const { corp, runner } = stats
      if (corp[k] === undefined || runner[k] === undefined) return null
      const max = Math.max(1, corp[k], runner[k])
      return <div key={k}>
        <dt>{k === 'spent' ? <Readout label="Credits spent" className="bare"
          help="Counts payments from the credit pool, cards and temporary run credits. Lost and expired credits don’t count.">
          {t('Credits spent')} <Glyph name="info" />
        </Readout> : t(captions[k])}</dt>
        {sides.map(side => <dd key={side} className={side}>
          <span className="srOnly">{t(sideName(side))} </span><b>{stats[side][k]}</b>
          <span className="statBar"><i style={{ width: 100 * stats[side][k]! / max + '%' }} /></span>
        </dd>)}
      </div>
    })}
  </dl>
}

function BasicClicks({ stats, side }: { stats: MatchStats; side: Side }) {
  const { t } = useLanguage()
  const { basicCredit, basicDraw } = stats[side]
  if (basicCredit === undefined || basicDraw === undefined) return null
  return <div className={'statClicks ' + side}>
    <strong>{t('You')}</strong>
    <span>{t('Clicks for 1 credit')} <b>{basicCredit}</b></span>
    <span>{t('Clicks to draw')} <b>{basicDraw}</b></span>
  </div>
}

function AgendaRow({ moment, winning, replay }: { moment: AgendaMoment; winning: boolean; replay: (step: number) => void }) {
  const { t, title, translate } = useLanguage()
  const cardArt = useCardArt()
  const { side, turn, points, id, step, server } = moment
  const action = side === 'corp' ? winning ? 'Winning score' : 'Scored' : winning ? 'Winning steal' : 'Stolen'
  return <button className={'statAgenda ' + side} data-step={step} onClick={() => replay(step)}>
    {cards[id] && <img alt="" src={cardArt(cards[id].art)} />}
    <span><b>{[t('Turn') + ' ' + turn, t(action), server && translate(serverName(server))].filter(Boolean).join(' · ')}</b>
      <strong>{title({ id })}</strong></span>
    {points !== undefined && <b>{points > 0 ? '+' : ''}{points}</b>}
    <Glyph name="play" /><span className="srOnly">{t('Replay this move')}</span>
  </button>
}

const tabs = ['Totals', 'Economy', 'Agendas'] as const

export function Scorecard({ view, review, online }: { view: View; review: MatchReview; online: boolean }) {
  const { t } = useLanguage()
  const [tab, select] = useState<typeof tabs[number]>('Totals')
  const [turn, choose] = useState<number>()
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
    <div className={'matchStats ' + view.winner} ref={pane}>
      <ScoreHeader view={view} />
      {!stats ? error ? <div role="alert"><p>{t(error)}</p>
        <button onClick={review.openStats} disabled={!online}>{t('Retry')}</button></div>
        : <p role="status">{t(file ? 'Stats unavailable for this recording.' : 'Loading…')}</p> : <>
        <div className="statTabs" role="group" aria-label={t('Stats')}>
          {tabs.map(name => <button key={name} aria-pressed={name === tab}
            onClick={() => select(name)}>{t(name)}</button>)}
        </div>
        {stats.runs === undefined && <p>{t('Some totals are unavailable for this recording.')}</p>}
        {tab === 'Totals' && <>
          <Runs stats={stats} />
          <Totals stats={stats} rows={stats.runs === undefined ? ['peakCredits'] : ['agendas', 'draws', 'installs', 'plays', 'spent']} />
          {winning && <AgendaRow moment={winning} winning replay={replay} />}
        </>}
        {tab === 'Economy' && <>
          <CreditTimeline samples={stats.turns} index={turn ?? stats.turns.length - 1} choose={choose} replay={replay} />
          <Totals stats={stats} rows={['spent', 'nonPool', 'peakCredits']} />
          <BasicClicks side={view.side} stats={stats} />
        </>}
        {tab === 'Agendas' && <>
          {stats.agendas.map((a, i) => <AgendaRow key={i} moment={a} winning={a === winning} replay={replay} />)}
          {!stats.agendas.length && stats.runs !== undefined && <p>{t('No agendas scored or stolen.')}</p>}
        </>}
      </>}
    </div>
  </Modal>
}

import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import { serverName } from '../../engine/messages.ts'
import type { Exercise } from '../../story/course.ts'
import { winCondition } from '../../outcomes.ts'
import { sides } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Details, Modal } from '../shared.tsx'
import { identityArt } from './boundaryArt.ts'
import { CreditTimeline } from './CreditTimeline.tsx'
import { cause } from './ending.tsx'
import { replayCaption, replayMove } from './ReplayMoves.tsx'
import type { MatchStats } from './matchStats.ts'
import { Readout } from './Readout.tsx'
import type { MatchReview } from './Review.tsx'
import './scorecard.css'

export function ScoreHeader({ view, heading, context, points }: {
  view: View; heading: ReactNode; context: string; points: boolean
}) {
  const { t, title } = useLanguage()
  const cardArt = useCardArt()
  return <header className="statScore" aria-label={points ? t('Agenda points') : t('Match result')}>
    <section>{heading}{context && <small>{context}</small>}</section>
    {sides.map(side => {
      const face = view[side].identity
      return <div key={side} className={side} data-side={side}>
        <img alt="" src={identityArt(face, cardArt)} />
        <span>{t(sideName(side))}{view.side === side && ' · ' + t('You')}<strong>{identityName(title(face))}</strong></span>
        {points && <b>{view[side].points}</b>}
      </div>
    })}
  </header>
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
  agendas: 'Agenda cards', draws: 'Cards drawn', installs: 'Cards installed', plays: 'Operations / events',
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
      return <div key={k} data-stat={k}>
        <dt>{k === 'spent' ? <Readout label="Credits spent" className="bare"
          help="Counts payments from the credit pool, cards and temporary run credits. Lost and expired credits don’t count.">
          {t('Credits spent')}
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

// The last move is the outcome unless the player picked a specific flag.
// A score on a flatline or a mission finish need not be a points victory.
function ResultMove({ view, review, lesson, puzzle, explain, canPlay, replay }: {
  view: View; review: MatchReview; lesson?: Exercise; puzzle: boolean; explain: boolean; canPlay: boolean; replay: (n?: number) => void
}) {
  const language = useLanguage()
  const { t, translate, title } = language
  const cardArt = useCardArt()
  const [inspect, setInspect] = useState<string>()
  const { file, totals } = review.stats ?? {}
  const position = review.expandable && review.tab !== 'Economy' ? undefined : review.position
  const last = file && file.tape.views.length - 1
  const step = position?.step ?? last
  const award = position?.award ?? totals?.agendas.findLast(a => a.step === step)
  const decisive = explain && winCondition(view) === 'points' ? view.agendaWin : undefined
  const final = step === last && (!position?.award ||
    (!!decisive && award?.side === view.winner && award?.id === decisive.source))
  const outcome = final && explain ? cause(view, language, lesson) : undefined
  const winning = final && decisive
  const moment = winning && view.winner ? {
    id: winning.source, side: view.winner, turn: view.turn,
    points: view[view.winner].points - winning.previous,
    server: view.servers.find(s => s.id === winning.from)?.label ??
      (award?.id === winning.source ? award.server : undefined),
  } : !outcome ? award : undefined
  const source = moment?.id ?? outcome?.source
  const card = source && cards[source]
  const move = file && step !== undefined && replayMove(file.tape, step, puzzle)
  const side = moment?.side ?? (final ? view.winner : move && move.actor) ?? view.active
  const action = side === 'corp' ? winning ? 'Winning score' : 'Scored' : winning ? 'Winning steal' : 'Stolen'
  const moveName = step !== undefined && t('Move {n}', { n: step })
  const stamp = moment ? [!winning && (puzzle ? moveName : t('Turn') + ' ' + moment.turn), t(action),
    moment.server && translate(serverName(moment.server))].filter(Boolean).join(' · ')
    : move && [translate(move.groupMessage), move.actor && t(sideName(move.actor)), moveName].filter(Boolean).join(' · ')
  const caption = move && replayCaption(move, language)
  if (!card && !outcome?.message && !move) return null
  return <section className={'statAgenda ' + side} aria-label={t(final ? 'Match outcome' : 'Replay move')}>
    {card ? <button className="decisive" data-card={card.id} data-preview={cardArt(card.art)}
      aria-haspopup="dialog" onClick={() => setInspect(card.id)}>
      <img alt="" src={cardArt(card.art)} />
      <span>{moment && <b>{stamp}</b>}<strong>{title({ id: card.id })}</strong></span>
      {moment?.points !== undefined && <b>{moment.points > 0 ? '+' : ''}{moment.points}</b>}
    </button> : outcome?.message ? <p>{outcome.message}</p> :
      <span title={caption || undefined}><b>{stamp}</b><strong>{caption}</strong></span>}
    <button className="bare playStat" data-step={step} disabled={!canPlay}
      aria-label={t('Replay this move')} title={t('Replay this move')} onClick={() => replay(step)}>
      <Glyph name="play" />
    </button>
    {card && outcome?.message && <p className="cause">{outcome.message}</p>}
    {inspect && <Modal close={() => setInspect(undefined)} wide><Details card={cards[inspect]} /></Modal>}
  </section>
}

export function Scorecard({ view, review, lesson, puzzle, explain, available, online, moving, replay }: {
  view: View; review: MatchReview; lesson?: Exercise; puzzle: boolean; explain: boolean; available: boolean; online: boolean
  moving: boolean; replay: (n?: number) => void
}) {
  const { t } = useLanguage()
  const { expandable, tab, selectTab, position, choose } = review
  const body = useRef<HTMLElement>(null)
  const previous = useRef(tab)
  useLayoutEffect(() => {
    if (expandable && tab && !previous.current) body.current?.scrollIntoView({ block: 'nearest' })
    previous.current = tab
  }, [tab, expandable])
  // Arc measures the destination before the recording arrives.
  const { file, totals, error } = (!moving && review.stats) || {}
  const pending = available && online && !file && !error
  const canPlay = available && (online || !!file) && !review.loading
  const detail = <ResultMove {...{ view, review, explain, lesson, puzzle, canPlay, replay }} />
  return <section className="recap" ref={body} data-tab={tab} data-details={totals?.runs !== undefined || undefined}
    data-ready={!!tab && (!!totals || pending) || undefined}>
    {expandable && (explain || tab === 'Economy') && detail}
    {(expandable ? available : !!totals || pending) && <div className="statTabs" role="group" aria-label={t('Stats')}>
      {tabs.map(name => <button key={name} aria-pressed={expandable ? undefined : name === tab}
        aria-expanded={expandable ? name === tab : undefined}
        onClick={() => selectTab(expandable && tab === name ? undefined : name)}>
        {t(name)}{expandable && <Glyph name="chevron" />}
      </button>)}
    </div>}
    {!expandable && detail}
    {!tab ? null : !totals || !file ? <div className="statNotice" role="status">
      {error ? <>{t(error)} <button onClick={review.openStats} disabled={!online}>{t('Retry')}</button></> :
        t(pending ? 'Loading…' : !online ? 'Reconnecting…' : 'Stats unavailable for this recording.')}
    </div> : <>
      <div className="recapTotals">
        {totals.runs === undefined && <p>{t('Some totals are unavailable for this recording.')}</p>}
        <Runs stats={totals} />
        <Totals stats={totals} rows={['agendas', 'draws', 'installs', 'plays', 'spent', 'nonPool', 'basicCredit', 'basicDraw']} />
      </div>
      <CreditTimeline tape={file.tape} agendas={totals.agendas} position={position} puzzle={puzzle}
        choose={p => { selectTab('Economy'); choose(p) }} replay={replay} />
    </>}
  </section>
}

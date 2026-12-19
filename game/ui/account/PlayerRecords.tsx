import { catalogKey } from '../i18n/messages.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { display } from '../i18n/slots.ts'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import { matchSummary } from '../../matchSearch.ts'
import { winCondition, winMessage, type WinCondition } from '../../outcomes.ts'
import type { ModeRecord, PlayerMetric, PlayerPrivacy, PlayerRecord, RecentGame } from '../../playerCard.ts'
import { replayExpired, rival } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { useCardArt } from '../cards/artwork.ts'
import { identityName } from '../cards/names.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import type { SessionFrame } from '../Frame.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { SavedResult } from '../MatchHistory.tsx'
import { sideName } from '../playerName.ts'
import { Select } from '../Select.tsx'
import { Audience } from './PlayerPrivacy.tsx'
import { ProfileName } from './ProfileName.tsx'

const sides = ['runner','corp'] as const
const groups = ['both', ...sides] as const
type Group = typeof groups[number]

function useLabels() {
  const { t, locale, card, translate } = useLanguage()
  const name = (id: string) => cards[id] ? identityName(card(cards[id]).title, cards[id].title) : t('Identity')
  const num = (v?: number) => v === undefined ? '—' : v.toLocaleString(locale)
  const percent = (n: number, total: number) => total ? (n / total).toLocaleString(locale, { style: 'percent' }) : '—'
  const wl = ({ wins, games, draws = 0 }: { wins: number; games: number; draws?: number }) => {
    const record = t('{wins} W · {losses} L', { wins: display(num(wins)), losses: display(num(games - wins - draws)) })
    return draws ? record + ' · ' + t('{n} D', { n: display(num(draws)) }) : record
  }
  const finish = (k?: WinCondition | 'other') => k && k !== 'other' ? translate(winMessage(k)) : t('Other')
  return { name, num, percent, wl, finish, t, locale }
}

const rows = {
  agendas: 'Agenda cards', broken: 'Subroutines broken', fired: 'Subroutines fired',
  spent: 'Credits spent', nonPool: 'Paid outside the pool', draws: 'Cards drawn',
  installs: 'Cards installed', plays: 'Operations / events', basicCredit: 'Clicks for 1 credit', basicDraw: 'Clicks to draw',
} as const

function Scorecards({ records, record, group, expanded, toggle, hidden }: {
  records: ModeRecord; record: PlayerRecord; group: Group; expanded: boolean; toggle(): void; hidden: boolean
}) {
  const { t, num, percent } = useLabels()
  if (!record.totals || !record.games) return null
  const bySeat = sides.filter(side => group === 'both' || side === group)
    .map(side => ({ side, r: group === 'both' ? records[side] : record }))
  const single = group !== 'both'
  const compact = single && expanded && !!record.totals.games
  const sub = group === 'corp' ? 'fired' : 'broken'
  const agenda = (side: Side) => side === 'runner' ? 'Agendas stolen' : 'Agendas scored'
  function coverage(r: PlayerRecord, metric?: PlayerMetric) {
    const n = metric ? r.totals?.coverage[metric] : r.totals?.games
    if (metric && (n === undefined || n === r.totals?.games)) return
    return <span className="pcCoverage">{t('Games with totals · {n} / {total}', { n: display(num(n ?? 0)), total: display(num(r.games)) })}</span>
  }
  function stat(label: string, r: PlayerRecord, key: PlayerMetric, side?: Side) {
    return <span className={'pcStat ' + (side || '')} key={label}>
      <strong>{num(r.totals?.values[key])}</strong> {t(catalogKey(label))}{coverage(r,key)}
    </span>
  }
  const scope = <span className="pcRow pcMeta">{coverage(record)}{hidden && <Audience audience="private" />}</span>
  return <section>
    {!!record.totals.games && <button className="pcStats bare" data-compact={compact || undefined} aria-expanded={expanded} onClick={toggle}>
      {compact ? scope : <>
        {bySeat.map(({side, r}) => stat(agenda(side),r,'agendas',side))}
        {single && stat(rows[sub], record, sub)}
        {stat(rows.spent, record, 'spent')}
      </>}
      <span>{t(expanded ? 'Hide totals' : 'All totals')} <Glyph name="chevron" /></span>
    </button>}
    {!compact && scope}
    {expanded && !!record.totals.games && <div className="pcDetail">
      <div className="pcRuns">{bySeat.map(({side,r}) => {
        const { runs, successfulRuns } = r.totals?.values ?? {}
        const sub = side === 'runner' ? 'broken' : 'fired'
        if (single && (runs === undefined || successfulRuns === undefined)) return null
        return <section key={side} className={side}>
          {!single && <><h3>{t(sideName(side))}</h3>{coverage(r)}</>}
          {runs !== undefined && successfulRuns !== undefined && <>
            <span>{t(side === 'runner' ? 'Successful runs' : 'Successful runs faced')} · {num(successfulRuns)} / {num(runs)}
              {runs > 0 && ' (' + percent(successfulRuns, runs) + ')'}</span>
            {coverage(r,'runs')}
            <span aria-hidden="true" className="pcMeter"><i style={{ transform: `scaleX(${runs ? successfulRuns/runs : 0})` }} /></span>
          </>}
          {!single && r.totals?.values[sub] !== undefined && <span>{t(rows[sub])} · {num(r.totals.values[sub])}{coverage(r,sub)}</span>}
        </section>
      })}</div>
      <table>
        <thead><tr><th scope="col">{t('Totals')}</th>
          {bySeat.map(({side}) => <th scope="col" className={side} key={side}>{t(sideName(side))}</th>)}</tr></thead>
        <tbody>{(Object.keys(rows) as (keyof typeof rows)[]).filter(k =>
          ((k !== 'broken' && k !== 'fired') || (single && k === sub)) &&
          bySeat.some(({r}) => r.totals?.values[k] !== undefined)).map(k =>
          <tr key={k}><th scope="row">{t(single && k === 'agendas' ? agenda(group) : rows[k])}</th>
            {bySeat.map(({side,r}) => <td key={side}>{num(r.totals?.values[k])}{coverage(r,k)}</td>)}</tr>)}</tbody>
      </table>
      {record.totals.games < record.games && <p>{t('Games without saved totals still count toward your record.')}</p>}
    </div>}
  </section>
}

function RecentRow({ game, frame }: { game: RecentGame; frame: SessionFrame }) {
  const { name, wl, finish, t, locale } = useLabels()
  const art = useCardArt()
  const { brief: g, vs } = game
  const { status, opponent } = matchSummary(g,t)
  const [open, expand] = useState(false)
  const [modal, show] = useState(false)
  const enemy = rival(g.side)
  const expired = replayExpired(g)
  const blocked = !expired && !frame.conn.online
  const total = g.totals?.[g.side]
  const date = new Date(g.at)
  const day = date.toLocaleDateString(locale, { month: 'short', day: 'numeric' })
  function seat(side: Side) {
    const id = g.identities?.[side]
    return <span className={'pcSeat ' + side}>
      {id && cards[id] && <span className="pcArt"><img loading="lazy" alt="" src={art(cards[id].art)} /></span>}
      <span className="pcStack"><span>{side === g.side ? t('You') + ' · ' + t(sideName(side))
        : <ProfileName name={opponent} profileKey={frame.conn.online ? g.opponent?.profileKey : undefined} />}</span>
        {id && <strong>{name(id)}</strong>}</span>
    </span>
  }
  return <>
    <div className="pcGame">
      <span className="pcStack"><strong className={g.winner === 'draw' ? undefined : g.side === g.winner ? 'pcWin' : 'pcLoss'}>{t(catalogKey(status))}</strong>
        <time dateTime={date.toISOString()}>{day}</time></span>
      {seat(g.side)}{seat(enemy)}
      <span className="pcStack pcScore">{g.score && <strong>{g.score[g.side]}–{g.score[enemy]}</strong>}{finish(winCondition(g))}</span>
      <button className="pcToggle bare" aria-expanded={open} aria-label={[t(catalogKey(status)), day, t(sideName(g.side)), opponent].join(' · ')}
        onClick={() => expand(!open)}><Glyph name="chevron" /></button>
    </div>
    {open && <div className="pcDetail">
      <div className="pcRow">
        <div className="pcStack">{t('Record against {name}', { name: opaque(opponent) })}<strong>{wl(vs)}</strong></div>
        <div className="pcActions">
          {blocked ? ['Result', 'Replay'].map(label =>
            <DisabledButton key={label} label={t(catalogKey(label))} reason={t('Connecting to your saved games…')}>
              {label === 'Replay' && <Glyph name="replay" />}{t(catalogKey(label))}
            </DisabledButton>) : <>
            <button onClick={() => expired ? show(true) : frame.nav.profileMatch(g.id,false)}>{t('Result')}</button>
            {expired ? <span>{t('Replay expired')}</span> : <button onClick={() => frame.nav.profileMatch(g.id,true)}>
              <Glyph name="replay" />{t('Replay')}</button>}
          </>}
        </div>
      </div>
      {total && <div className="pcList">
        {total.agendas !== undefined && <span>{t(g.side === 'runner' ? 'Agendas stolen' : 'Agendas scored')} · {total.agendas}</span>}
        {total.spent !== undefined && <span>{t('Credits spent')} · {total.spent}</span>}
        {total.draws !== undefined && <span>{t('Cards drawn')} · {total.draws}</span>}
      </div>}
    </div>}
    {modal && <SavedResult game={g} close={() => show(false)} />}
  </>
}

export function PlayerRecords({ records, frame, privacy }: { records: ModeRecord; frame: SessionFrame; privacy?: PlayerPrivacy }) {
  const { name, t, num, percent, wl, finish } = useLabels()
  const art = useCardArt()
  const [group, setGroup] = useState<Group>('both')
  const [identity, select] = useState('')
  const [expanded, toggle] = useState(false)
  const choices = records.identities?.filter(id => id.side === group) ?? []
  const selected = choices.find(x => x.id === identity)
  const r = selected ?? records[group]
  const result = selected && <span className="pcIdentityRecord">{wl(r)} · {percent(r.wins,r.games)}</span>
  const shared = privacy && privacy.audience !== 'private'
  const empty = <p className="pcNoData"><Glyph name="deck" />{t('No completed games yet.')}</p>
  if (!records.both.games) return empty
  return <>
    <div className="pcRecords" role="group" aria-label={t('Lifetime record')}>
      {groups.map(key => {
        const rec = records[key]
        const id = records.identities?.find(x => x.side === key)?.id
        return <button key={key} className={'pcTile ' + key} aria-pressed={group === key}
          onClick={() => { setGroup(key === group ? 'both' : key); select('') }}>
          {id && cards[id] && <span className="pcArt" title={t('Most played') + ' · ' + name(id)}><img alt="" src={art(cards[id].art)} /></span>}
          <span><Glyph name={key === 'both' ? 'deck' : key} /> {t(key === 'both' ? 'Both sides' : sideName(key))}</span>
          <strong>{percent(rec.wins,rec.games)} <small>{t('Win rate')}</small></strong>
          <span>{wl(rec)}</span>{key !== 'both' && <Glyph name="chevron" />}
        </button>
      })}
    </div>
    {group !== 'both' && choices.length > 0 && <div key={group} className={'pcIdentities ' + group}>
      <div className="pcRow pcMeta">{t('Identities played')}{shared && !privacy.identities && <Audience audience="private" />}</div>
      {choices.length > 4 ? <>
        <Select aria-label={t('Identity')} value={identity} onChange={e => select(e.target.value)}>
          <option value="">{t('All identities')}</option>
          {choices.map(x => <option value={x.id} key={x.id}>{name(x.id)} · {num(x.games)}</option>)}
        </Select>
        {result}
      </> : <div className="pcChoices">{choices.map(x =>
        <button key={x.id} aria-pressed={x.id === identity} onClick={() => select(x.id === identity ? '' : x.id)}>
          {name(x.id)} <span>{num(x.games)}</span>{selected === x && result}
        </button>)}</div>}
    </div>}
    <Scorecards records={records} group={group} record={r} expanded={expanded}
      toggle={() => toggle(!expanded)} hidden={!!shared && !privacy.totals} />
    {!r.games && empty}
    {!!r.wins && (!privacy || expanded || group !== 'both' || !r.totals?.games) && <div className="pcFinishes">
      <h3>{t('Wins by finish')}</h3>
      <div className="pcList">{Object.entries(r.finishes).map(([k,n]) =>
        <span key={k}><strong>{num(n)}</strong> {finish(k as keyof typeof r.finishes)}</span>)}</div>
    </div>}
    {privacy && !!r.gamesRecent?.length && <section>
      <div className="pcRow pcRecent"><h2>{t('Recent games')}</h2>
        <button className="bare" onClick={() => frame.nav.go('archive')}>{t('Match history')} <Glyph name="arrow" /></button></div>
      {r.gamesRecent.map(g => <RecentRow key={group + identity + g.brief.id} game={g} frame={frame} />)}
      <footer className="pcMeta pcRow"><span>{t('By start date · Your points first')}</span>
        <span><Glyph name="lock" /> {t(shared && privacy.recent ? 'Visitors see summaries only' : 'Match history is private')}</span></footer>
    </section>}
    {!privacy && group === 'both' && !!records.recent?.length && <section>
      <h2 className="pcRecent">{t('Recent results')}</h2>
      <div className="pcResults">{records.recent.map((g,i) =>
        <div key={i} className="pcStack">
          <strong className={g.finish === 'simultaneousPoints' ? undefined : g.won?'pcWin':'pcLoss'}>{t(g.finish === 'simultaneousPoints' ? 'Game drawn' : g.won?'Victory':'Defeat')}</strong>
          {t(sideName(g.side))}<span>{finish(g.finish)}</span>
        </div>)}</div>
    </section>}
  </>
}

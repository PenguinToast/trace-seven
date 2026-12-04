import { replayExpired, type Brief } from '../protocol.ts'
import { contactIds } from '../heist/contacts.ts'
import { nextUnlock, runnerFor } from '../heist/kits.ts'
import { ended, maxSecurity, raid, recruited, signatures, totalKits, type Collection, type Heist } from '../heist/model.ts'
import { corpPlans, corps, divisions, factionKeys } from '../heist/plans.ts'
import { availableRunners, factionOf, kitCount, runnerIds, stockLevel } from '../heist/roster.ts'
import { HeistBook } from './heistBook.tsx'
import { missionGoal } from './heistContracts.tsx'
import { CorpFiles } from './heistOpposition.tsx'
import { debrief, HeistPath } from './heistProgress.tsx'
import { Network } from './heistRoute.tsx'
import { runnerName } from './heistRunners.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import { two } from './shared.tsx'
import './heistRecords.css'

const matchupCount = runnerIds.length * factionKeys.length

function Matchups({ c }: { c: Collection }) {
  const available = availableRunners(c)
  return <div className="matchupBook">
    <h3>Highest security beaten <small>{Object.keys(c.records ?? {}).length}/{matchupCount} matchups</small></h3>
    <table className="heistRecords" aria-label="Highest security cleared by matchup">
      <thead><tr><th scope="col">Runner</th>{factionKeys.map(f =>
        <th key={f} scope="col">{f === 'hb' ? 'HB' : corps[f].name}</th>
      )}</tr></thead>
      <tbody>{runnerIds.map(r => <tr key={r} data-team={factionOf(r)} data-locked={!available.includes(r) || undefined}>
        <th scope="row">{runnerName(r)} {!available.includes(r) && <Glyph name="lock" />}</th>
        {factionKeys.map(f => {
          const level = c.records?.[r + '/' + f]
          return <td key={f} data-level={level}>{level ? levels[level - 1] : '–'}</td>
        })}
      </tr>)}</tbody>
    </table>
    <p>Win finales against two different Corp factions with one Runner to unlock their signature.</p>
  </div>
}

function Career({ c }: { c: Collection }) {
  const tier = maxSecurity(c), upcoming = nextUnlock(stockLevel(c))
  const contacts = contactIds.filter(id => recruited(c, id))
  return <>
    <header className="securityTrack">
      <small><Glyph name="heist" /> {c.attempts} {c.attempts === 1 ? 'heist' : 'heists'} finished</small>
      <h3>Security {levels[tier - 1]}</h3>
      <div aria-hidden="true">{levels.map((v, i) => <span key={v} data-open={i < tier || undefined} />)}</div>
      <p>{tier === 4 ? 'Win the Security IV finale to earn Overdrive card art.' :
        'Win a finale on Security ' + levels[tier - 1] + ' to unlock Security ' + levels[tier] + '.'}</p>
    </header>
    <div className="masterMarks">
      <span><Glyph name="runner" />Runners<b>{availableRunners(c).length}/{runnerIds.length}</b></span>
      <span><Glyph name="deck" />Signatures<b>{kitCount(c)}/{totalKits}</b></span>
      <span><Glyph name="camp" />Contacts<b>{contacts.length}/{contactIds.length}</b></span>
      <span><Glyph name="hand" />Loans<b>{Object.keys(c.favors ?? {}).length}/{contactIds.length}</b></span>
    </div>
    {upcoming && <div className="nextUpgrade">
      <small>Next upgrade · {stockLevel(c)}/{upcoming.count} signatures</small>
      <strong>{upcoming.reward}</strong>
    </div>}
    {c.unlocked.length === signatures.length && <div className="careerBest">
      <small>Personal bests</small>
      <span>Perfect heists <b>{c.perfect.length}/{totalKits} signatures</b></span>
      <span>Security IV <b>{Object.values(c.clears).filter(n => n === 4).length}/{totalKits} signatures</b></span>
      <span>Security IV <b>{Object.values(c.records ?? {}).filter(n => n === 4).length}/{matchupCount} matchups</b></span>
      <span>Security IV <b>{Object.values(c.favors ?? {}).filter(n => n === 4).length}/{contactIds.length} contacts</b></span>
    </div>}
  </>
}

function CurrentRoute({ match, next }: { match: Brief; next: Heist }) {
  const done = ended(match)
  const site = raid(next)
  return <section className="nextLead">
    <small>Heist {two(next.attempt)} · Security {levels[next.security - 1]}</small>
    <h3>{done ? debrief(match) : runnerFor(next).title}</h3>
    <HeistPath h={next} winner={done ? match.winner : undefined} />
    {!done && site && <p>{missionGoal(site)}</p>}
    {next.sites && (next.job === 'hq' || next.sites.some(s => s.result)) && <Network h={next} summary />}
    {!done && next.job !== 'hq' && <p>{next.dossier?.plan ? corpPlans[next.dossier.plan].title : 'Breach HQ to scout the plan.'} {next.dossier?.ice ? 'Main ice · ' + next.dossier.ice : 'Breach R&D to identify the main ice.'}</p>}
  </section>
}

export function RecordBook({ c, last, match, next, review, close }: {
  c: Collection; last?: Brief; match?: Brief; next?: Heist; review?: (id: string) => void; close: () => void
}) {
  const overview = <div className="heistOverview">
    <Career c={c} />
    {match && next && <CurrentRoute match={match} next={next} />}
    {last?.heist && <div className="lastHeist">
      <div>
        <small>Last heist · {runnerFor(last.heist).title} · Security {levels[last.heist.security - 1]}</small>
        <strong>{debrief(last)}{last.score && last.heist.job === 'hq' && ' · ' + last.score.runner + '–' + last.score.corp}</strong>
      </div>
      {review && !replayExpired(last) && <button onClick={() => review(last.id)}>View result <Glyph name="arrow" /></button>}
    </div>}
  </div>
  return <HeistBook title="Heist records" close={close} pages={[
    { name: 'Overview', content: overview },
    { name: 'Matchups', count: Object.keys(c.records ?? {}).length + '/' + matchupCount, content: <Matchups c={c} /> },
    { name: 'Corp files', count: Object.keys(c.opposition ?? {}).length + '/' + Object.keys(divisions).length,
      content: <CorpFiles seen={c.opposition} recent={last?.heist?.division} /> },
  ]} />
}

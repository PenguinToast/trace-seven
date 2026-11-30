import type { ReactNode } from 'react'
import { cards } from '../catalog.ts'
import { runnerFor, sideboardFor } from '../heist/kits.ts'
import { challenge, jobNames, maxSecurity, raid, signatures, trainingRaid, type Collection, type Heist, type Prep, type RunnerKey, type Security, type Site } from '../heist/model.ts'
import { bossFor, corps, planFor, relayGuards, type CorpKey } from '../heist/plans.ts'
import { jobTurns, prepKit, safeExitCredits } from '../heist/rules.ts'
import { systems } from '../heist/systems.ts'
import { CardLink, goals, HeistCard, title } from './heistCards.tsx'
import { HeistSides } from './heistLoadout.tsx'
import { levels, shortPower, shortThreat, systemIcons } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import './heistRoute.css'

export function Crew({ h, c, runner, corp, signature, level }: {
  h: Heist; c: Collection; runner: (r: RunnerKey) => void; corp: (p: CorpKey) => void
  signature: () => void; level: (s: Security) => void
}) {
  const playable = maxSecurity(c)
  const next = c.unlocked.length === signatures.length && challenge(c, h)
  const boss = bossFor(h)
  return <div className="raidCrew">
    <HeistSides h={h} runner={runner} corp={corp} records={c.records} />
    <button className="heistSide" aria-label="Choose signature" aria-haspopup="dialog" onClick={signature}>
      <span className="loadoutArt" style={{backgroundImage: 'url(' + cards[h.signature].art + ')'}} />
      <span><small>Signature</small><strong>{title(h.signature)}</strong></span><Glyph name="swap" />
    </button>
    <label className="raidLevel"><small>Security</small>
      <select value={h.security} onChange={e => level(Number(e.target.value) as Security)}>
        {['Standard', 'Extra ice', 'Hard finale', 'Commanders'].map((t, i) =>
          <option key={i} value={i + 1} disabled={playable < i + 1}>
            {levels[i]} · {t}{playable < i + 1 && ' (locked)'}
          </option>)}
      </select>
    </label>
    {(boss || next) && <div className="raidContext">
    {boss && <div className="raidLeader"><CardLink id={boss.identity} note="Finale" />
      <span>1 pt · {boss.ready === 'rd' ? 'R&D' : 'Server 1'} ice rezzed</span></div>}
    {next && <button className="raidNextPair" onClick={() => { runner(next.runner); corp(next.corp) }}>
      Try {runnerFor({ ...h, runner: next.runner }).title} vs {next.corp === 'hb' ? 'HB' : corps[next.corp].name} · Unbeaten on {levels[h.security - 1]} <Glyph name="swap" />
    </button>}
    </div>}
  </div>
}

export function Outcome({ site, summary = false }: { site: Site; summary?: boolean }) {
  const { result, system } = site
  const owned = result === 'stolen', closed = result === 'off'
  const spec = systems[system]
  return <div className="raidEffect" data-side={closed ? 'off' : owned ? 'runner' : 'corp'}>
    <Glyph name={systemIcons[system]} />
    <span><strong>{spec.name}</strong><small>{owned ? 'Stolen' : closed ? 'Offline' : 'Corp'}</small>
      <span>{summary ? jobNames[site.job] + (result === 'lost' ? ' · Job lost' : result ? ' · ' + title(site.loot) : ' · Skipped')
        : owned ? spec.boon : closed ? '+' + safeExitCredits + '₡ at Headquarters.' : spec.threat}</span>
    </span>
  </div>
}

export function Network({ h, summary }: { h: Heist; summary?: boolean }) {
  const active = h.sites?.filter(s => summary || s.result !== 'off') ?? []
  if (summary) return <div className="raidNetwork">{active.map(s => <Outcome key={s.job} site={s} summary />)}</div>
  return <div className="raidNetwork">
    {active.map(({ system, result }) => {
      const owned = result === 'stolen'
      return <details className="raidPower" key={system} data-side={owned ? 'runner' : 'corp'}>
        <summary><Glyph name={systemIcons[system]} />
          {owned ? 'Yours' : 'Corp'} · {owned ? shortPower[system] : shortThreat[system]}
        </summary>
        <span><b>{systems[system].name}</b> · {owned ? systems[system].boon : systems[system].threat}</span>
      </details>
    })}
  </div>
}

function Relay({ h, borrow }: { h: Heist; borrow?: (id: string) => void }) {
  const guards = h.dossier?.ice && relayGuards(h.dossier.ice)
  const loan = prepKit(h).rig[0]
  return <section className="relayLoan">
    {borrow && <label>Borrow a breaker
      <select value={loan} onChange={e => borrow(e.target.value)}>
        {runnerFor(h).breakers.map((id, i) => <option key={id} value={id}>
          {title(id)} · {['Barrier', 'Code gate', 'Sentry'][i]}
        </option>)}
      </select>
    </label>}
    <span>{guards ? 'HQ · ' + guards.hq + '  /  R&D · ' + guards.rd :
      'HQ uses the main ice type. R&D takes the next in the cycle. Barrier → code gate → sentry → barrier.'}</span>
  </section>
}

const art: Record<Prep, string> = { warehouse: 'street', lab: 'workbench', evidence: 'dispatch', relay: 'relay' }

export function Briefing({ h, collection, choose, borrow, intel, opening }: {
  h: Heist; collection: Collection; choose?: (p: Prep) => void; borrow?: (id: string) => void
  intel: ReactNode; opening: ReactNode
}) {
  const site = raid(h)!
  const first = trainingRaid(h)
  const previous = h.sites!.find(s => s.result)
  const open = h.sites!.filter(s => !s.result)
  const other = previous && open.find(s => s !== site)
  const { system, job } = site
  const perfect = h.security >= 3 && previous?.result === 'stolen' && !collection.perfect.includes(h.signature)
  const labTip = h.attempt === 1 && job === 'lab' && h.runner === 'criminal' && sideboardFor(h).includes('tread_lightly')
  const { name, boon, threat } = systems[system]
  const bonus = job === 'evidence' ? 'Breach HQ and R&D at any time.' : 'Then breach Server 1.'
  const fresh = (s: Site) => !collection.unlocked.includes(s.loot)
  return <div className="raidLayout">
    <section className="raidMenu">
      {first ? <div className="raidIntro">
        <h2>Two raids. One finale.</h2>
        <span>Keep one new card you recover, even if you lose.</span>
        <ol>
          <li><b>Warehouse</b>Breach Archives, then HQ. Your breakers for both servers start installed.</li>
          <li><b>Choose another site</b>Scout HQ for the Corp’s plan and R&amp;D for its ice.</li>
          <li><b>Headquarters</b>Bring both pickups to the finale. Steal 7 points to unlock Security II.</li>
        </ol>
      </div> : <>
        {previous && <div className="raidPrior"><Outcome site={previous} /></div>}
        <p>{perfect ? <>Steal one more system and win for a <b>Perfect heist</b>.</>
          : previous ? 'The other site stays with the Corp.' : 'Raid two sites. The Corp uses the one you leave.'}</p>
        <div className="raidChoices" role="group" aria-label={previous ? 'Last raid' : 'First raid'}>
          {open.map(s => <button key={s.job} disabled={!choose} onClick={() => choose?.(s.job)}
            aria-label={jobNames[s.job]} aria-pressed={s.job === job}
            aria-description={jobTurns(s.job) + ' turns. ' + goals[s.job] + ' ' + title(s.loot) + ' · ' + systems[s.system].name}>
            <span className="raidTile" style={{backgroundImage: 'url(/cel-' + art[s.job] + '.webp)'}}>
              {s.job === job && <Glyph name="check" />}
              <span title={jobTurns(s.job) + ' Runner turns'}><Glyph name="lock" /> {jobTurns(s.job)}</span>
            </span>
            <span>
              <span className="raidTop"><strong>{jobNames[s.job]}</strong>
                <span>{title(s.loot)}{fresh(s) && <i aria-label="New signature"/>}</span>
              </span>
              <span className="raidUpside"><Glyph name={systemIcons[s.system]} />{systems[s.system].name} · {shortPower[s.system]}</span>
              <span className="raidDownside"><Glyph name="corp" />{shortThreat[s.system]}</span>
            </span>
          </button>)}
        </div>
        {previous && <details className="raidIntel">
          <summary>{planFor(h)?.title ?? 'Plan unknown'} · {h.dossier?.ice ?? 'Ice unknown'}</summary>
          {intel}
        </details>}
        {!previous && <small>Scout HQ for the plan · R&amp;D for ice</small>}
      </>}
    </section>
    <section className="raidPreview" aria-live="polite" key={job}>
      <div className="raidTarget" style={{backgroundImage: 'url(/cel-' + art[job] + '.webp)'}}>
        <small><Glyph name="lock" /> {jobTurns(job)} Runner turns · {jobNames[job]}</small>
        <h2>{goals[job]}</h2>
        {first && <span className="raidIntroRig">Your breakers for both servers start installed.</span>}
        {labTip && <span>Try Tread Lightly in hand. Run events cut Sang Kancil’s boost to 1₡.</span>}
        {job === 'evidence' && <span>Server 1 starts with an agenda.</span>}
      </div>
      <div className="raidSteps">
        {job === 'relay' && <Relay h={h} borrow={borrow} />}
        <HeistCard id={site.loot} unlock={site.loot} note={(fresh(site) ? 'New loot' : 'Loot') +
          (first ? ' · Starts in hand' : ' · +' + safeExitCredits + '₡ on safe exit')} />
        <div className="raidEffect" data-side="runner">
          <Glyph name={systemIcons[system]} />
          <span><strong>{first ? 'Steal ' : 'Risk loot · Steal '}{name}</strong>
            <span>{!first && <b>{bonus} </b>}{boon}</span></span>
        </div>
        {!!other && <div className="raidEffect" data-side="corp">
          <Glyph name={systemIcons[other.system]} />
          <span><strong>Leave {systems[other.system].name} to the Corp</strong><span>{systems[other.system].threat}</span></span>
        </div>}
        {!first && <details><summary>Safe exit or risk it?</summary>
          <p>Leave with {title(site.loot)} and {safeExitCredits} finale credits to disable {name}. Push for the card and {name} instead. You can use a stolen system on every remaining job.</p>
          <p>If you miss the deadline, the Corp keeps {name} at Headquarters. {threat}</p>
          <p>Flatline or concede and the heist ends. You can still keep a card from an earlier raid.</p>
        </details>}
        {opening}
      </div>
    </section>
  </div>
}

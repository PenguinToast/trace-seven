import { Select } from './Select.tsx'
import { useState, type ReactNode } from 'react'
import { Modal } from './shared.tsx'
import { cards } from '../catalog.ts'
import { pinOnly, runnerFor } from '../heist/kits.ts'
import { challenge, maxSecurity, raid, raidCount, signatures, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type RunnerKey, type Security, type Site } from '../heist/model.ts'
import { corps, relayGuards } from '../heist/plans.ts'
import { auditCredits, pinnedOpening, prepKit, probeHost, raidBreaker, safeExitCredits } from '../heist/rules.ts'
import { deadline, raidCorpGoal } from '../heist/timing.ts'
import { systems } from '../heist/systems.ts'
import { bonusText, missionName, missionGoal, payloadText, Response } from './heistContracts.tsx'
import { network, serverName } from '../heist/contacts.ts'
import { prizeId, prizeLane, systemId, corpLanes } from '../heist/physical.ts'
import { CardLink, HeistCard, lootSwap, title } from './heistCards.tsx'
import { RunnerPicker } from './heistLoadout.tsx'
import { FinaleIntel } from './heistIntel.tsx'
import { levels, shortPower, shortThreat, systemIcons } from './heistSymbols.ts'
import { raidGuard, theftWarning } from '../heist/reinforcement.ts'
import { Glyph } from './icons.tsx'
import { Readout } from './table/Readout.tsx'
import './heistRoute.css'

export function Crew({ h, c, runner, signature, level }: {
  h: Heist; c: Collection; runner: (r: RunnerKey) => void
  signature: () => void; level: (s: Security) => void
}) {
  const playable = maxSecurity(c)
  const next = c.unlocked.length === signatures.length && challenge(c, h)
  const kit = <>
    <span className="loadoutArt" style={{backgroundImage: 'url(' + cards[h.signature].art + ')'}} />
    <span><small>Signature</small><strong>{title(h.signature)}</strong></span>
  </>
  return <div className="raidCrew">
    <RunnerPicker h={h} runner={runner} collection={c} />
    {c.unlocked.length > 1 ? <button className="heistSide" aria-label="Choose signature" aria-haspopup="dialog" onClick={signature}>
      {kit}<Glyph name="swap" />
    </button> : <div className="heistSide">{kit}</div>}
    {playable > 1 ? <label className="raidLevel"><small>Security</small>
      <Select value={h.security} onChange={e => level(Number(e.target.value) as Security)}>
        {['First breach', 'Extra ice', 'Corp response', 'Commanders'].map((t, i) =>
          <option key={i} value={i + 1} disabled={playable < i + 1}>
            {levels[i]} · {t}{playable < i + 1 && ' (locked)'}
          </option>)}
      </Select>
    </label> : <div className="raidOpponent raidFixedLevel"><span><small>Security</small>First breach</span></div>}
    <div className="raidOpponent">
      <Glyph name="corp" /><span><small>Corp</small>Drawn on entry</span>
    </div>
    {next && <button className="raidNextRunner" onClick={() => runner(next.runner)}>
      Try {runnerFor({ ...h, runner: next.runner }).title} · {next.cleared}/{Object.keys(corps).length} Corps cleared on {levels[h.security - 1]} <Glyph name="swap" />
    </button>}
  </div>
}

export function Outcome({ site, summary = false, payload }: { site: Site; summary?: boolean; payload?: Heist['payload'] }) {
  const { result, system } = site
  const owned = result === 'stolen', closed = result === 'off'
  const spec = systems[system]
  return <div className="raidEffect" data-side={closed ? 'off' : owned ? 'runner' : 'corp'}>
    <Glyph name={systemIcons[system]} />
    <span><strong>{site.audit && owned ? payloadText(payload) : spec.name}</strong><small>{owned ? 'Stolen' : closed ? 'Offline' : 'Corp'}</small>
      <span>{summary ? missionName(site) + (result === 'lost' ? ' · Job lost' : result === 'scored' ? ' · Corp scored · ' + title(site.loot) : result ? ' · ' + title(site.loot) : ' · Skipped')
        : owned ? (site.audit ? 'Project secured. The system is offline.' : spec.boon) : closed ? '+' + safeExitCredits + '₡ at Headquarters.' : spec.threat}</span>
    </span>
  </div>
}

export function Network({ h, summary, compact }: { h: Heist; summary?: boolean; compact?: boolean }) {
  const active = h.sites?.filter(s => summary ? h.job === 'hq' || s.result : s.result !== 'off') ?? []
  if (summary) return <div className="raidNetwork">{active.map(s => <Outcome key={s.job} site={s} payload={h.payload} summary />)}</div>
  return <div className="raidNetwork">
    {active.map(({ system, result, audit }) => {
      const owned = result === 'stolen'
      if (audit && owned) return <div className="raidWatch" key={system}><Glyph name="check" />{payloadText(h.payload)}</div>
      const id = systemId(system, owned ? 'hardware' : 'upgrade')
      const index = active.filter(s => s.result !== 'stolen').findIndex(s => s.system === system)
      return <div className="raidSystem" key={system} data-side={owned ? 'runner' : 'corp'}>
        <HeistCard id={id} note={owned ? 'Installed · Hardware' : serverName(corpLanes[index]) + ' · Upgrade'}
          tip={compact ? (owned ? shortPower[system] : shortThreat[system]) : (owned ? systems[system].boon : systems[system].threat)} />
      </div>
    })}
  </div>
}

function Relay({ h, borrow }: { h: Heist; borrow?: (id: string) => void }) {
  const guards = h.dossier?.ice && relayGuards(h.dossier.ice)
  const loan = borrow && (prepKit(h).rig[0] ?? raidBreaker(h))
  return <section className="relayLoan">
    {borrow && <label>{(h.edition ?? 0) >= 13 ? 'Breaker in hand · pay to install' : 'Borrow a breaker'}
      <Select value={loan} onChange={e => borrow(e.target.value)}>
        {runnerFor(h).breakers.map((id, i) => <option key={id} value={id}>
          {title(id)} · {['Barrier', 'Code gate', 'Sentry'][i]}
        </option>)}
      </Select>
    </label>}
    <span>{guards ? 'HQ · ' + guards.hq + '  /  R&D · ' + guards.rd :
      'HQ uses the main ice type. R&D takes the next in the cycle. Barrier → code gate → sentry → barrier.'}</span>
  </section>
}

const art: Record<Prep, string> = { warehouse: 'street', lab: 'workbench', evidence: 'dispatch', relay: 'relay' }

export function Briefing({ h, collection, choose, borrow, intel, opening, invite }: {
  h: Heist; collection: Collection; choose?: (p: Prep) => void; borrow?: (id: string) => void
  intel: ReactNode; opening: ReactNode; invite?: ReactNode
}) {
  const [reading, read] = useState(false)
  const site = raid(h)!
  const first = trainingRaid(h)
  const paid = (h.edition ?? 0) >= 13
  const random = pinnedOpening(h)
  const patch = random && probeHost(h)
  const limit = (job: Prep) => deadline({ edition: h.edition, job })
  const schedule = (job: Prep) => limit(job) === undefined
    ? 'Corp wins at ' + raidCorpGoal + ' points' : limit(job) + ' Runner turns'
  // Up to two completed sites appear on the planning screen. The first
  // may have been selected from anywhere on the original map.
  const previous = h.sites!.filter(s => s.result).sort((a, b) => Number(b.job === h.first) - Number(a.job === h.first))
  const open = h.sites!.filter(s => !s.result)
  const count = raidCount(h)
  const last = h.stage === count
  const other = last && open.find(s => s !== site)
  const { system, job } = site
  const perfect = h.security >= 3 && previous.length > 0 && previous.every(s => s.result === 'stolen') && !collection.perfect.includes(h.signature)
  const { name, boon } = systems[system]
  const lane = prizeLane(site)
  const remote = lane === 'remote1'
  const guard = theftWarning(h, site)
  const wall = raidGuard(h, site)
  const fresh = (s: Site) => !collection.unlocked.includes(s.loot)
  return <div className="raidLayout" data-intro={first || undefined}>
    <section className="raidMenu">
      {invite}
      <Response h={h} />
      {first ? <div className="raidIntro">
        <small>Warehouse · First raid</small>
        <ol>
          <li><b>Breach Archives</b>One sentry guards Archives.</li>
          <li><b>Breach HQ</b>This ends the raid and reveals the Corp’s plan.</li>
        </ol>
        <div className="raidOptional">
          <b>Optional · Server 1</b>Steal {name} before the raid ends. {paid ? 'One facedown ice guards it.' : 'One code gate guards it.'}
        </div>
        <p className="raidIntroScout">An R&amp;D breach reveals the main ice in the finale.</p>
      </div> : <>
        {!!previous.length && <div className="raidPrior">
          <div className="raidLog" aria-label="Finished raids">
            {previous.map(s => {
              const owned = s.result === 'stolen', lost = s.result === 'lost'
              const spec = systems[s.system]
              const status = owned ? (s.audit ? payloadText(h.payload) : spec.name + ' stolen')
                : lost ? 'Job lost' : s.result === 'scored' ? 'Corp scored' : '+' + safeExitCredits + '₡'
              const help = (lost ? 'No loot. ' : 'Loot · ' + title(s.loot) + '. ') +
                (owned ? s.audit ? 'The system is offline.' : spec.boon
                  : s.result === 'off' ? spec.name + ' is offline. +' + safeExitCredits + '₡ in the finale.'
                  : (s.result === 'scored' ? '+' + safeExitCredits + '₡ in the finale. ' : '') + 'Corp · ' + spec.name + '. ' + spec.threat)
              const label = missionName(s) + ' · ' + status
              return <Readout key={s.job} className="heistTipLink" data-side={owned ? 'runner' : s.result === 'off' ? 'off' : 'corp'}
                help={help} label={label}><Glyph name={systemIcons[s.system]} />{label}</Readout>
            })}
          </div>
          <FinaleIntel h={h} open={() => read(true)} />
        </div>}
        {perfect && <p>Perfect heist · {previous.length}/{count} raid bonuses secured.</p>}
        {!last && <p className="raidInstruction">{count - previous.length} raids left · The Corp keeps the skipped system.</p>}
        <div className="raidChoices" role="group" aria-label={h.stage === 1 ? 'First raid' : last ? 'Last raid' : 'Next raid'}>
          {open.map(s => <button key={s.job} disabled={!choose} onClick={() => choose?.(s.job)}
            aria-label={missionName(s)} aria-pressed={s.job === job}
            aria-description={schedule(s.job) + '. ' + missionGoal(s) + (urgentAudit(h, s) ? ' Advanced project. ' : ' ') + title(s.loot) + ' · ' + systems[s.system].name}>
            <span className="raidTile" style={{backgroundImage: 'url(/cel-' + art[s.job] + '.webp)'}}>
              {s.job === job && <Glyph name="check" />}
              <span title={schedule(s.job)}>{limit(s.job) === undefined
                ? <><Glyph name="corp" /> {raidCorpGoal}</> : <><Glyph name="lock" /> {limit(s.job)}</>}</span>
            </span>
            <span>
              <span className="raidTop"><strong>{missionName(s)}{urgentAudit(h, s) && ' · Urgent'}{s.contract && !s.audit && ' · ' + network[s.contract].name}</strong>
                <span>{title(s.loot)}{fresh(s) && <i aria-label="New signature"/>}</span>
              </span>
              {s.job === job && <span className="raidMobileGoal">{missionGoal(s)}</span>}
              <span className="raidUpside"><Glyph name={systemIcons[s.system]} />{s.audit ? 'Sell for ' + auditCredits + '₡ or publish' : systems[s.system].name + ' · ' + shortPower[s.system]}</span>
              <span className="raidDownside"><Glyph name="corp" />{shortThreat[s.system]}</span>
            </span>
          </button>)}
        </div>
        {other && <div className="skippedSystem" aria-live="polite">
          <small>Skip {missionName(other)} · Corp gets {systems[other.system].name}</small>
          <span>{systems[other.system].threat}</span>
        </div>}
        {!!previous.length && reading && <Modal label="Finale intel" close={() => read(false)}>{intel}</Modal>}
        {!previous.length && <small>Intel · HQ reveals the plan · R&amp;D reveals the main ice</small>}
      </>}
    </section>
    <section className="raidPreview" aria-live="polite" key={job}>
      <div className="raidTarget" style={{backgroundImage: 'url(/cel-' + art[job] + '.webp)'}}>
        <small><Glyph name={limit(job) === undefined ? 'corp' : 'lock'} /> {schedule(job)}{!first && ' · ' + missionName(site)}</small>
        <h2>{missionGoal(site)}</h2>
        {first && <span className="raidIntroRig">Archives · Sentry. HQ ends the raid. R&amp;D reveals the main ice.</span>}
        {job === 'evidence' && site.audit && <span>{urgentAudit(h, site) ? 'Server 1 starts with 2 advancements. The Corp may score next turn.' : 'The project starts in Server 1. If overwritten, it moves to Archives.'}</span>}
      </div>
      <div className="raidSteps">
        {job === 'relay' && <Relay h={h} borrow={borrow} />}
        {!random && site.contract && ['courier', 'technician'].includes(site.contract) &&
          <span className="raidWatch">Your contact puts the bonus breaker in hand. Pay to install it.</span>}
        {site.contract === 'dockworker' && <span className="raidWatch">HQ and Archives start with the same guard.</span>}
        {patch && <span className="raidWatch">Ghost Probe · Active while {title(patch)} is installed.</span>}
        <div className="raidRewards">
          <HeistCard id={site.loot} unlock={site.loot} note={fresh(site) ? 'Loot · New signature' : 'Loot · Collected'} />
          {site.audit ? <div className="raidEffect" data-side="runner">
            <Glyph name="archives" />
            <span><strong>Optional · Audit project</strong>
              <span>{bonusText(site)} {payloadText(undefined)}.</span></span>
          </div> : <div className="raidSystem" data-side="runner">
            <HeistCard id={prizeId(site)} note={'Optional · ' + serverName(lane) + (remote ? ' · Agenda' : ' · Upgrade')}
              tip={(remote ? 'Steal' : 'Trash') + ' for hardware. ' + boon} />
          </div>}
        </div>
        {wall && <span className="raidGuard">{wall.id ? <CardLink id={wall.id} note={'Rezzed ' + wall.type} /> : 'Guard · Rezzed ' + wall.type}</span>}
        <p className="raidPayout">Finish without {site.audit ? 'the project' : name} for <b>+{safeExitCredits}₡ at Headquarters</b>.</p>
        {guard && <span className="guardCost">On theft · {guard}</span>}
        <p className="raidCarry">{random ? lootSwap(h, site.loot) : 'Loot starts in hand next job.'}
          {first && pinOnly(h) && <><br />After raid 1, breakers join your opening choices.</>}
        </p>
        {!first && opening}
      </div>
    </section>
    {first && <div className="raidStarter">{opening}</div>}
  </div>
}

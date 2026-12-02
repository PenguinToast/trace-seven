import { Select } from './Select.tsx'
import { useState, type ReactNode } from 'react'
import { Modal } from './shared.tsx'
import { cards } from '../catalog.ts'
import { pinOnly, runnerFor, sideboardFor } from '../heist/kits.ts'
import { challenge, maxSecurity, raid, signatures, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type RunnerKey, type Security, type Site } from '../heist/model.ts'
import { corps, planFor, relayGuards } from '../heist/plans.ts'
import { auditCredits, pinnedOpening, prepKit, probeHost, raidBreaker, safeExitCredits } from '../heist/rules.ts'
import { deadline, raidCorpGoal } from '../heist/timing.ts'
import { systems } from '../heist/systems.ts'
import { bonusText, missionName, missionGoal, payloadText, Response } from './heistContracts.tsx'
import { network, serverName } from '../heist/contacts.ts'
import { prizeId, prizeLane, systemId, corpLanes } from '../heist/physical.ts'
import { CardLink, HeistCard, title } from './heistCards.tsx'
import { RunnerPicker } from './heistLoadout.tsx'
import { levels, shortPower, shortThreat, systemIcons } from './heistSymbols.ts'
import { raidGuard, theftWarning } from '../heist/reinforcement.ts'
import { Glyph } from './icons.tsx'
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

export function Network({ h, summary }: { h: Heist; summary?: boolean }) {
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
          tip={owned ? systems[system].boon : systems[system].threat} />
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
    {pinnedOpening(h) && <span>Use your sideboard pin to bring a breaker.</span>}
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
  const previous = h.sites!.find(s => s.result)
  const open = h.sites!.filter(s => !s.result)
  const other = previous && open.find(s => s !== site)
  const { system, job } = site
  const perfect = h.security >= 3 && previous?.result === 'stolen' && !collection.perfect.includes(h.signature)
  const labTip = h.attempt === 1 && job === 'lab' && h.runner === 'criminal' && sideboardFor(h).includes('tread_lightly')
  const { name, boon } = systems[system]
  const lane = prizeLane(site)
  const remote = lane === 'remote1'
  const guard = theftWarning(h, site)
  const wall = raidGuard(h, site)
  const [fracter, , killer] = runnerFor(h).breakers
  const sentryTip = random ? (killer === 'orca'
    ? 'Orca costs 10₡. You can scout first, but Jinteki’s sentries can deal net damage.'
    : 'A killer like ' + title(killer) + ' can protect you from sentries. You may risk a run without one.')
    : !paid ? title(killer) + ' starts installed for sentries.' :
    killer === 'orca' ? 'Orca costs 10₡. Scout first if you can risk a hit. Watch for net damage against Jinteki.' :
    'Install ' + title(killer) + ' (' + cards[killer].cost + '₡) for sentries, or risk a run without it.'
  const fresh = (s: Site) => !collection.unlocked.includes(s.loot)
  return <div className="raidLayout" data-intro={first || undefined}>
    <section className="raidMenu">
      {invite}
      <Response h={h} />
      {first ? <div className="raidIntro">
        <small>Your route</small>
        <ol>
          <li><b>Run Archives</b>{sentryTip}</li>
          <li><b>Optional · Server 1</b>Steal {name}{paid && ' behind one facedown ice'}.</li>
          <li><b>Finish at HQ</b>{(h.edition ?? 0) >= 15 ? 'Check for a barrier or code gate before your mulligan. ' : random ? 'Pin ' + title(fracter) + ' for barriers, or look for Mutual Favor. ' : paid ? 'After a successful run, Mutual Favor can find and install ' + title(fracter) + ' for barriers. ' : title(fracter) + ' breaks barriers. '}Breach HQ to learn the Corp’s plan.</li>
        </ol>
      </div> : <>
        {previous && <div className="raidPrior">
          <small>From {missionName(previous)}</small>
          <Outcome site={previous} payload={h.payload} />
          <div className="raidIntelLine">
            <b>{planFor(h)?.title ?? 'Plan unknown'}</b>
            <span>{h.dossier?.ice ? 'Main ice · ' + h.dossier.ice : 'Breach R&D for main ice'}</span>
          </div>
          {planFor(h) && <span className="planTip">{planFor(h)!.counterplay}</span>}
        </div>}
        {perfect && <p>Steal one more system and win for a <b>Perfect heist</b>.</p>}
        {!previous && <p>Choose two of three sites. The skipped system helps the Corp in the finale.</p>}
        <div className="raidChoices" role="group" aria-label={previous ? 'Last raid' : 'First raid'}>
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
              <span className="raidUpside"><Glyph name={systemIcons[s.system]} />{s.audit ? 'Sell for ' + auditCredits + '₡ or publish' : systems[s.system].name + ' · ' + shortPower[s.system]}</span>
              <span className="raidDownside"><Glyph name="corp" />{shortThreat[s.system]}</span>
            </span>
          </button>)}
        </div>
        {other && <div className="skippedSystem" aria-live="polite">
          <small>Skip {missionName(other)} · Corp gets {systems[other.system].name}</small>
          <span>{systems[other.system].threat}</span>
        </div>}
        {previous && <button className="bare raidIntel" onClick={() => read(true)} aria-haspopup="dialog">
          View finale intel <Glyph name="arrow" /></button>}
        {previous && reading && <Modal label="Finale intel" close={() => read(false)}>{intel}</Modal>}
        {!previous && <small>Scout HQ for the plan · R&amp;D for ice</small>}
      </>}
    </section>
    <section className="raidPreview" aria-live="polite" key={job}>
      <div className="raidTarget" style={{backgroundImage: 'url(/cel-' + art[job] + '.webp)'}}>
        <small><Glyph name={limit(job) === undefined ? 'corp' : 'lock'} /> {schedule(job)}{!first && ' · ' + missionName(site)}</small>
        <h2>{missionGoal(site)}</h2>
        {first && <span className="raidIntroRig">{pinOnly(h) ? 'Draw a breaker or find one with Mutual Favor. One facedown ice guards Server 1.' : random ? 'Pin a breaker or draw for it. Server 1 has one facedown ice.' : paid ? 'Breakers start in hand. Server 1 has one facedown ice.' : 'Server 1 starts behind a rezzed code gate.'}</span>}
        {labTip && <span>Play Tread Lightly. Sang Kancil boosts for 1₡ on that run.</span>}
        {job === 'evidence' && site.audit && <span>{urgentAudit(h, site) ? 'Server 1 starts with 2 advancements. The Corp may score next turn.' : 'The project starts in Server 1. If overwritten, look in Archives.'}</span>}
      </div>
      <div className="raidSteps">
        {job === 'relay' && <Relay h={h} borrow={borrow} />}
        {!random && site.contract && ['courier', 'technician'].includes(site.contract) &&
          <span className="raidWatch">Your contact puts the bonus breaker in hand. Pay to install it.</span>}
        {site.contract === 'dockworker' && <span className="raidWatch">HQ and Archives start with the same guard. One breaker covers both.</span>}
        {patch && <span className="raidWatch">Ghost Probe · Install {title(patch)} to activate the patch.</span>}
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
        <p className="raidCarry">{first && pinOnly(h)
          ? <>Raid 1 unlocks breakers. Win {title(site.loot)} for two more picks.</>
          : <>{random ? 'Loot joins your deck.' : 'Loot starts in hand next job.'}
            {fresh(site) && ' Keep one new kit, even on a loss.'}</>}</p>
        {!first && opening}
      </div>
    </section>
    {first && <div className="raidStarter">{opening}</div>}
  </div>
}

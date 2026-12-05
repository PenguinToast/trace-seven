import { useCardArt } from './cards/artwork.ts'
import { canDraft } from '../heist/drafts.ts'
import { SiteScene } from './art/SiteScene.tsx'
import { Readout } from './table/Readout.tsx'
import { Select } from './Select.tsx'
import { useState, type ReactNode } from 'react'
import { Modal } from './shared.tsx'
import { cards } from '../catalog.ts'
import { runnerFor } from '../heist/kits.ts'
import { challenge, maxSecurity, raid, raidCount, signatures, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type RunnerKey, type Security, type Site } from '../heist/model.ts'
import { corps, relayGuards } from '../heist/plans.ts'
import { pinnedOpening, prepKit, probeHost, raidBreaker, safeExitCredits } from '../heist/rules.ts'
import { RaidMap, RouteNotice, schedule } from './raidMap.tsx'
import { headquartersSites } from '../heist/routes.ts'
import { raidCorpGoal } from '../heist/timing.ts'
import { systems } from '../heist/systems.ts'
import { finaleBudget } from '../heist/response.ts'
import { bonusText, missionName, missionGoal, payloadText, Response } from './heistContracts.tsx'
import { network, serverName } from '../heist/contacts.ts'
import { boardRaid, prizeId, prizeLane, systemId, corpLanes } from '../heist/physical.ts'
import { CardLink, HeistCard, lootSwap, title } from './heistCards.tsx'
import { signaturesFor } from '../heist/roster.ts'
import { RunnerPicker } from './heistLoadout.tsx'
import { FinaleIntel } from './heistIntel.tsx'
import { levels, shortPower, shortThreat, systemIcons } from './heistSymbols.ts'
import { raidGuard, theftWarning } from '../heist/reinforcement.ts'
import { Glyph } from './icons.tsx'
import { sitePainting } from './art/sources.ts'
import './heistRoute.css'

export function Crew({ h, c, runner, signature, level }: {
  h: Heist; c: Collection; runner: (r: RunnerKey) => void
  signature: () => void; level: (s: Security) => void
}) {
  const cardArt = useCardArt()
  const playable = maxSecurity(c)
  const next = c.unlocked.length === signatures.length && challenge(c, h)
  const multiple = signaturesFor(c, h.runner ?? 'criminal').length > 1
  const kit = <>
    <span className="loadoutArt" style={{backgroundImage: 'url(' + cardArt(cards[h.signature].art) + ')'}} />
    <span><small>Signature</small><strong key={h.signature}>{title(h.signature)}</strong></span>
  </>
  const first = trainingRaid(h)
  return <div className="raidCrew" data-first={first || undefined}>
    <RunnerPicker h={h} runner={runner} collection={c} />
    <button className="heistSide" data-heist-slot="signature" aria-label={multiple ? 'Choose signature' : 'Your signature · ' + title(h.signature)}
      aria-haspopup="dialog" onClick={signature}>
      {kit}<Glyph name={multiple ? 'swap' : 'info'} />
    </button>
    {!first && (playable > 1 ? <label className="raidLevel"><small>Security</small>
      <Select value={h.security} onChange={e => level(Number(e.target.value) as Security)}>
        {['First breach', 'Extra ice', 'Response', 'Commander'].map((t, i) =>
          <option key={i} value={i + 1} disabled={playable < i + 1}>
            {levels[i]} · {t}{playable < i + 1 && ' (locked)'}
          </option>)}
      </Select>
    </label> : <div className="raidOpponent raidFixedLevel"><span><small>Security</small>First breach</span></div>)}
    {!first && <div className="raidOpponent">
      <Glyph name="corp" /><span><small>Corp · {finaleBudget(h)}₡ in finale</small>Revealed on entry</span>
    </div>}
    {next && <button className="raidNextRunner" onClick={() => runner(next.runner)}>
      {runnerFor({ ...h, runner: next.runner }).title} · {next.cleared}/{Object.keys(corps).length} Corp factions cleared on {levels[h.security - 1]} <Glyph name="swap" />
    </button>}
  </div>
}

function Outcome({ site, payload }: { site: Site; payload?: Heist['payload'] }) {
  const art = useCardArt()
  const { result, system, job } = site
  const owned = result === 'stolen', closed = result === 'off'
  const detail = !result ? 'Skipped' : result === 'lost' ? 'Job lost' :
    (result === 'scored' ? 'Corp scored · ' : '') + title(site.loot)
  return <div className="raidEffect"
    data-preview={closed || (site.audit && owned) ? undefined : art(cards[systemId(system, owned ? 'hardware' : 'upgrade')].art)}
    data-side={closed ? 'off' : owned ? 'runner' : 'corp'}>
    <span className="raidStamp" style={{backgroundImage: `url("${sitePainting(job)}")`}}>
      <Glyph name={systemIcons[system]} />
    </span>
    <span><strong>{site.audit && owned ? payloadText(payload) : systems[system].name}</strong>
      <small>{owned ? 'Stolen' : closed ? 'Offline' : 'Corp'}</small>
      <span>{missionName(site)} · {detail}</span>
    </span>
  </div>
}

export function Network({ h, summary, compact }: { h: Heist; summary?: boolean; compact?: boolean }) {
  const active = headquartersSites(h).filter(s => summary ? h.job === 'hq' || s.result : s.result !== 'off')
  if (summary) return <div className="raidNetwork">{active.map(s => <Outcome key={s.job} site={s} payload={h.payload} />)}</div>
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
  if (!guards && !borrow) return null
  return <section className="relayLoan">
    {borrow && <label>{(h.edition ?? 0) >= 13 ? 'Breaker in hand · pay to install' : 'Borrow a breaker'}
      <Select value={loan} onChange={e => borrow(e.target.value)}>
        {runnerFor(h).breakers.map((id, i) => <option key={id} value={id}>
          {title(id)} · {['Barrier', 'Code gate', 'Sentry'][i]}
        </option>)}
      </Select>
    </label>}
    {guards && <span>HQ · {guards.hq} / R&amp;D · {guards.rd}</span>}
  </section>
}

function Warehouse({ h, site, opening }: { h: Heist; site: Site; opening: ReactNode }) {
  const [details, show] = useState(false)
  const system = systems[site.system]
  return <>
    <div className="raidTarget">
      <SiteScene job={site.job} />
      <small>{missionName(site)}</small>
      <h2>Breach in order</h2>
      <div className="warehousePath">
        <span><Glyph name="archives" /><b>Archives</b>Corp’s discard pile</span>
        <Glyph name="arrow" />
        <span><Glyph name="hq" /><b>HQ</b>Corp’s hand</span>
      </div>
    </div>
    <div className="raidSteps">
      <p className="warehouseGoal">Run each server to reach its cards. Separate turns count.</p>
      <div className="raidRewards">
        <HeistCard h={h} id={site.loot} unlock={site.loot} note="Loot on win" />
      </div>
      <p className="warehouseLoss">At {raidCorpGoal} Corp points, the raid ends without loot. A flatline ends the heist.</p>
      <button className="raidMore" aria-label="Warehouse details · Optional bonus & starting hand" aria-haspopup="dialog" onClick={() => show(true)}>
        <Glyph name="info" /> Optional bonus &amp; starting hand <Glyph name="chevron" />
      </button>
    </div>
    {details && <Modal label="Warehouse details" close={() => show(false)}>
      <section className="warehouseDetails">
        <small>Warehouse · Optional bonus</small>
        <h2>Cash or hardware?</h2>
        <p>A win without {system.name} gives you <b>+{safeExitCredits}₡ in the finale</b>.</p>
        <div className="raidSystem">
          <HeistCard id={prizeId(site)} note="Server 1 · Agenda" tip={system.boon} />
        </div>
        <p>If stolen before the raid ends, {system.name} starts installed in later games instead.</p>
        <p>{lootSwap(h, site.loot)}</p>
        {opening}
        <p>HQ breaches reveal the finale plan. R&amp;D breaches reveal the main ice type.</p>
      </section>
    </Modal>}
  </>
}

function Objective({ h, active }: { h: Heist; active: boolean }) {
  const site = raid(h)!
  const { job } = site
  return <div className="raidTarget" inert={!active}>
    {active && <SiteScene job={job} />}
    <small>{missionName(site)}{urgentAudit(h, site) && ' · Urgent'}{site.contract && ' · ' + network[site.contract].name}
      <span><Glyph name={job === 'relay' ? 'lock' : 'corp'} /> {schedule(h, job)}</span>
    </small>
    <h2>{missionGoal(site)}</h2>
    {job === 'switchyard' && <span>Any order. Two ice guard Server 1.</span>}
    {job === 'skyhook' && <span>Any number of turns. Two ice guard Server 1.</span>}
    {job === 'sluice' && <span>Server 1 has two ice. Server 2 has one.</span>}
    {job === 'vault' && <span>Two ice guard Server 1. Servers 2 and 3 have one each.</span>}
    {job === 'evidence' && site.audit && <span>{urgentAudit(h, site) ? 'Server 1 starts with 2 advancements.' : 'The project starts in Server 1.'}</span>}
  </div>
}

function RaidTerms({ h, active, collection, borrow }: {
  h: Heist; active: boolean; collection: Collection; borrow?: (id: string) => void
}) {
  const site = raid(h)!
  const { system, job } = site
  const random = pinnedOpening(h)
  const patch = random && probeHost(h)
  const { name, boon } = systems[system]
  const lane = prizeLane(site)
  const remote = lane === 'remote1'
  const guard = theftWarning(h, site)
  const wall = raidGuard(h, site)
  const fresh = !collection.unlocked.includes(site.loot)
  return <div className="raidTerms" inert={!active}>
    {job === 'relay' && <Relay h={h} borrow={borrow} />}
    {!random && site.contract && ['courier', 'technician'].includes(site.contract) &&
      <span className="raidWatch">Your contact puts the bonus breaker in hand. Pay to install it.</span>}
    {site.contract === 'dockworker' && <span className="raidWatch">HQ and Archives start with the same guard.</span>}
    {patch && <span className="raidWatch">Ghost Probe · Active while {title(patch)} is installed.</span>}
    <div className="raidRewards">
      <HeistCard h={h} id={site.loot} unlock={site.loot} note={fresh ? 'Loot · New' : 'Loot · Owned'} />
      {site.audit ? <div className="raidEffect" data-side="runner">
        <Glyph name="archives" />
        <span><strong>Optional · Audit project</strong>
          <span>{bonusText(site)} {payloadText(undefined)}.</span></span>
      </div> : <div className="raidSystem" data-side="runner">
        <HeistCard id={prizeId(site)} note={'Optional · ' + serverName(lane) + (remote ? ' · Steal' : ' · Trash') + ' for hardware'}
          tip={boon} />
      </div>}
    </div>
    {wall && <span className="raidGuard">{wall.id ? <CardLink id={wall.id} note={'Rezzed ' + wall.type} /> : 'Guard · Rezzed ' + wall.type}</span>}
    <p className="raidPayout">Win without {site.audit ? 'the project' : name} · <b>+{safeExitCredits}₡ in the finale</b></p>
    {guard && <span className="guardCost">On theft · {guard}</span>}
    {canDraft(h) ? <p className="raidCarry">Win · Site loot or a trial kit</p> :
      !random && <p className="raidCarry">Loot starts in hand next job.</p>}
  </div>
}

export function Briefing({ h, choices, collection, target, choose, borrow, intel, opening, invite }: {
  h: Heist; choices: Site[]; collection: Collection; target?: Prep; choose?: (p: Prep) => void; borrow?: (id: string) => void
  intel: ReactNode; opening: ReactNode; invite?: ReactNode
}) {
  const [reading, read] = useState(false)
  const site = raid(h)!
  const first = trainingRaid(h) && boardRaid(h) && h.job === 'warehouse'
  const previous = h.sites!.filter(s => s.result)
  const count = raidCount(h)
  const perfect = h.security >= 3 && previous.length > 0 && previous.every(s => s.result === 'stolen') && !collection.perfect.includes(h.signature)
  // Compare the available routes at their natural size. Only the selected
  // one owns a moving scene, and the map and scroll panes stay mounted.
  const plans = choices.map(({ job }) => job === h.job ? h : { ...h, job, first: h.stage === 1 ? job : h.first })
  return <div className="raidLayout" data-first={first || undefined}>
    <section className="raidMenu" aria-label="New Angeles">
      {invite}
      <RaidMap h={h} choices={choices} collection={collection} target={target} choose={choose} />
      <div className="mapEdge">
        <div className="raidVariants" aria-live="polite">
          {plans.map(plan => <div key={plan.job} inert={plan.job !== h.job}>
            <RouteNotice h={plan} committed={!choose} />
          </div>)}
        </div>
        <Response h={h} />
        {perfect && <span className="raidWatch">Perfect heist · {previous.length}/{count} raid bonuses secured.</span>}
        {previous.length ? <FinaleIntel h={h} open={() => read(true)} /> : !first &&
          <div className="mapScout">
            <Readout className="heistTipLink" label="Scout HQ" help="An HQ breach reveals the Corp’s plan for the finale.">
              <Glyph name="hq" /> HQ reveals finale plan</Readout>
            <Readout className="heistTipLink" label="Scout R&D" help="An R&D breach reveals which ice type makes up 11 of the 15 defenses in the finale.">
              <Glyph name="rd" /> R&amp;D reveals main ice</Readout>
          </div>}
        {reading && <Modal label="Finale intel" close={() => read(false)}>{intel}</Modal>}
      </div>
    </section>
    {first ? <section className="raidPreview">
      <Warehouse h={h} site={site} opening={opening} />
    </section> : <section className="raidPreview" aria-live="polite">
      <div className="raidVariants raidObjectives">
        {plans.map(plan => <Objective key={plan.job} h={plan} active={plan.job === h.job} />)}
      </div>
      <div className="raidSteps">
        <div className="raidVariants">
          {plans.map(plan => <RaidTerms key={plan.job} h={plan} active={plan.job === h.job} collection={collection} borrow={borrow} />)}
        </div>
        {opening}
      </div>
    </section>}
  </div>
}

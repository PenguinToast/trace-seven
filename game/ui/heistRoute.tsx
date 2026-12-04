import { useCardArt } from './cards/artwork.ts'
import { canDraft } from '../heist/drafts.ts'
import { SiteScene } from './art/SiteScene.tsx'
import { Readout } from './table/Readout.tsx'
import { Select } from './Select.tsx'
import { useState, type ReactNode } from 'react'
import { Modal } from './shared.tsx'
import { cards } from '../catalog.ts'
import { pinOnly, runnerFor } from '../heist/kits.ts'
import { challenge, maxSecurity, raid, raidCount, signatures, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type RunnerKey, type Security, type Site } from '../heist/model.ts'
import { corps, relayGuards } from '../heist/plans.ts'
import { pinnedOpening, prepKit, probeHost, raidBreaker, safeExitCredits } from '../heist/rules.ts'
import { RaidMap, RouteNotice, schedule } from './raidMap.tsx'
import { headquartersSites } from '../heist/routes.ts'
import { systems } from '../heist/systems.ts'
import { finaleBudget } from '../heist/response.ts'
import { bonusText, missionName, missionGoal, payloadText, Response } from './heistContracts.tsx'
import { network, serverName } from '../heist/contacts.ts'
import { prizeId, prizeLane, systemId, corpLanes } from '../heist/physical.ts'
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
    <span><small>Signature</small><strong>{title(h.signature)}</strong></span>
  </>
  return <div className="raidCrew">
    <RunnerPicker h={h} runner={runner} collection={c} />
    <button className="heistSide" aria-label={multiple ? 'Choose signature' : 'Your signature · ' + title(h.signature)}
      aria-haspopup="dialog" onClick={signature}>
      {kit}<Glyph name={multiple ? 'swap' : 'info'} />
    </button>
    {playable > 1 ? <label className="raidLevel"><small>Security</small>
      <Select value={h.security} onChange={e => level(Number(e.target.value) as Security)}>
        {['First breach', 'Extra ice', 'Response', 'Commander'].map((t, i) =>
          <option key={i} value={i + 1} disabled={playable < i + 1}>
            {levels[i]} · {t}{playable < i + 1 && ' (locked)'}
          </option>)}
      </Select>
    </label> : <div className="raidOpponent raidFixedLevel"><span><small>Security</small>First breach</span></div>}
    <div className="raidOpponent">
      <Glyph name="corp" /><span><small>Corp · {finaleBudget(h)}₡ at HQ</small>Drawn on entry</span>
    </div>
    {next && <button className="raidNextRunner" onClick={() => runner(next.runner)}>
      Try {runnerFor({ ...h, runner: next.runner }).title} · {next.cleared}/{Object.keys(corps).length} Corp factions cleared on {levels[h.security - 1]} <Glyph name="swap" />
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
  return <section className="relayLoan">
    {borrow && <label>{(h.edition ?? 0) >= 13 ? 'Breaker in hand · pay to install' : 'Borrow a breaker'}
      <Select value={loan} onChange={e => borrow(e.target.value)}>
        {runnerFor(h).breakers.map((id, i) => <option key={id} value={id}>
          {title(id)} · {['Barrier', 'Code gate', 'Sentry'][i]}
        </option>)}
      </Select>
    </label>}
    <span>{guards ? 'HQ · ' + guards.hq + '  /  R&D · ' + guards.rd :
      'HQ → R&D follows the cycle barrier → code gate → sentry → barrier.'}</span>
  </section>
}

export function Briefing({ h, collection, target, choose, borrow, intel, opening, invite }: {
  h: Heist; collection: Collection; target?: Prep; choose?: (p: Prep) => void; borrow?: (id: string) => void
  intel: ReactNode; opening: ReactNode; invite?: ReactNode
}) {
  const [reading, read] = useState(false)
  const site = raid(h)!
  const first = trainingRaid(h)
  const paid = (h.edition ?? 0) >= 13
  const random = pinnedOpening(h)
  const patch = random && probeHost(h)
  const previous = h.sites!.filter(s => s.result)
  const count = raidCount(h)
  const { system, job } = site
  const perfect = h.security >= 3 && previous.length > 0 && previous.every(s => s.result === 'stolen') && !collection.perfect.includes(h.signature)
  const { name, boon } = systems[system]
  const lane = prizeLane(site)
  const remote = lane === 'remote1'
  const guard = theftWarning(h, site)
  const wall = raidGuard(h, site)
  const fresh = (s: Site) => !collection.unlocked.includes(s.loot)
  return <div className="raidLayout">
    <section className="raidMenu" aria-label="New Angeles">
      {invite}
      <RaidMap h={h} collection={collection} target={target} choose={choose} />
      <div className="mapEdge">
        <RouteNotice h={h} />
        <Response h={h} />
        {perfect && <span className="raidWatch">Perfect heist · {previous.length}/{count} raid bonuses secured.</span>}
        {previous.length ? <FinaleIntel h={h} open={() => read(true)} /> :
          <div className="mapScout">
            <Readout className="heistTipLink" label="Scout HQ" help="HQ is the Corp’s hand. Get through its defenses and breach it during any raid to learn the Corp’s plan for the finale.">
              <Glyph name="hq" /> HQ reveals finale plan</Readout>
            <Readout className="heistTipLink" label="Scout R&D" help="R&D is the Corp’s deck. Breach it to learn which type of ice makes up 11 of the 15 defenses in the finale.">
              <Glyph name="rd" /> R&amp;D reveals main ice</Readout>
          </div>}
        {reading && <Modal label="Finale intel" close={() => read(false)}>{intel}</Modal>}
      </div>
    </section>
    <section className="raidPreview" aria-live="polite" key={job}>
      <div className="raidTarget">
        <SiteScene job={job} />
        <small>{missionName(site)}{urgentAudit(h, site) && ' · Urgent'}{site.contract && ' · ' + network[site.contract].name}
          <span><Glyph name={job === 'relay' ? 'lock' : 'corp'} /> {schedule(h, job)}</span>
        </small>
        <h2>{missionGoal(site)}</h2>
        {first && <span>Breach the discard pile, then the Corp’s hand. That ends the raid.</span>}
        {job === 'switchyard' && <span>Any order. Two ice guard Server 1.</span>}
        {job === 'skyhook' && <span>Any number of turns. Two ice guard Server 1.</span>}
        {job === 'sluice' && <span>Server 1 has two ice. Server 2 has one.</span>}
        {job === 'exchange' && <span>Extra accesses and repeat visits count.</span>}
        {job === 'vault' && <span>Two ice guard Server 1. Servers 2 and 3 have one each.</span>}
        {job === 'evidence' && site.audit && <span>{urgentAudit(h, site) ? 'Server 1 starts with 2 advancements. The Corp may score next turn.' : 'The project starts in Server 1. If overwritten, it moves to Archives.'}</span>}
      </div>
      <div className="raidSteps">
        {job === 'relay' && <Relay h={h} borrow={borrow} />}
        {!random && site.contract && ['courier', 'technician'].includes(site.contract) &&
          <span className="raidWatch">Your contact puts the bonus breaker in hand. Pay to install it.</span>}
        {site.contract === 'dockworker' && <span className="raidWatch">HQ and Archives start with the same guard.</span>}
        {patch && <span className="raidWatch">Ghost Probe · Active while {title(patch)} is installed.</span>}
        <div className="raidRewards">
          <HeistCard h={h} id={site.loot} unlock={site.loot} note={fresh(site) ? 'Win · New loot' : 'Win · Owned loot'} />
          {site.audit ? <div className="raidEffect" data-side="runner">
            <Glyph name="archives" />
            <span><strong>Optional · Audit project</strong>
              <span>{bonusText(site)} {payloadText(undefined)}.</span></span>
          </div> : <div className="raidSystem" data-side="runner">
            <HeistCard id={prizeId(site)} note={'Optional · ' + serverName(lane) + (remote ? ' · Agenda' : ' · Upgrade')}
              tip={(first ? (paid ? 'One facedown ice. ' : 'One code gate. ') : '') + (remote ? 'Steal' : 'Trash') + ' for hardware. ' + boon} />
          </div>}
        </div>
        {wall && <span className="raidGuard">{wall.id ? <CardLink id={wall.id} note={'Rezzed ' + wall.type} /> : 'Guard · Rezzed ' + wall.type}</span>}
        <p className="raidPayout">Leave {site.audit ? 'the project' : name} for <b>+{safeExitCredits}₡ in the finale</b>.</p>
        {guard && <span className="guardCost">On theft · {guard}</span>}
        <p className="raidCarry">{canDraft(h) ? 'On a win, take this loot or try a surprise mastery kit.' :
          random ? lootSwap(h, site.loot) : 'Loot starts in hand next job.'}
          {first && pinOnly(h) && <><br />After raid 1, breakers join your opening choices.</>}
        </p>
        {opening}
      </div>
    </section>
  </div>
}

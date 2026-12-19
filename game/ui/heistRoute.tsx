import { catalogKey } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'
import { visibleLimit } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { useCardArt } from './cards/artwork.ts'
import { canDraft } from '../heist/drafts.ts'
import { SiteScene } from './art/SiteScene.tsx'
import { LessonContent, LessonText } from './table/LessonText.tsx'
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
import { finaleBudget, responseFor } from '../heist/response.ts'
import { bonusText, ContactBonus, missionName, missionGoal, payloadText, Response, watchText } from './heistContracts.tsx'
import { network } from '../heist/contacts.ts'
import { raidServer } from './table/raidGoals.ts'
import { boardRaid, prizeId, prizeLane, systemId, corpLanes } from '../heist/physical.ts'
import { CardLink, HeistCard, lootSwap, useHeistText } from './heistCards.tsx'
import { RunnerPicker } from './heistLoadout.tsx'
import { FinaleIntel } from './heistIntel.tsx'
import { levels, shortPower, shortThreat, systemIcons } from './heistSymbols.ts'
import { raidGuard, theftWarning } from '../heist/reinforcement.ts'
import { Glyph } from './icons.tsx'
import { sitePainting } from './art/sources.ts'
import './heistRoute.css'

function SecurityPicker({ h, playable, level }: { h: Heist; playable: Security; level: (s: Security) => void }) {
  const { t, list } = useLanguage()
  const [open, show] = useState(false)
  const r = responseFor(h)
  const close = () => show(false)
  const guards: string[] = [raidServer('remote1', t)]
  if (h.security === 2) guards.push(list([t('HQ'), t('R&D')], 'disjunction'))
  if (h.security >= 3) guards.push(t('R&D'), list([t('HQ'), t('Archives')], 'disjunction'))
  const setup = t('{n} ice', { n: guards.length }) + ' · ' + finaleBudget(h) + '₡'
  const name = t('Security {0}', { 0: levels[h.security - 1] })
  return <>
    <button className="heistSide raidSecurity" data-heist-tip={playable > 1 ? 'level' : undefined}
      aria-haspopup="dialog" onClick={() => show(true)}>
      <Glyph name="corp" />
      <span><small>{name} · {t('Finale')}</small><strong>{setup}</strong></span>
      <Glyph name={playable > 1 ? 'swap' : 'info'} />
    </button>
    {open && <Modal label={t('Security')} close={close}>
      <section className="securityPicker">
        <h2>{t('Security')} · {t('Headquarters')}</h2>
        <p><LessonText>You meet the Corp in the first raid. Security changes the finale. The ice in raids stays the same.</LessonText></p>
        <div className="securityOptions" role="group" aria-label={t('Security')}>
          {levels.map((rank, i) => <button key={rank} disabled={visibleLimit(i >= playable, 'status')} aria-pressed={i + 1 === h.security}
            aria-label={t('Security {0}', { 0: rank })} onClick={() => level(i + 1 as Security)}>
            {i >= playable && <Glyph name="lock" />} {rank}</button>)}
        </div>
        <div className="securitySetup" aria-live="polite">
          <strong><Glyph name="corp" /> {t('Corp')} · {setup}</strong>
          <span><LessonText values={{ 0: display(guards.join(' + ')) }}>{'Ice protecting {0}'}</LessonText></span>
          {r && <span><LessonContent>{watchText(raidServer(r.target, t), t)}</LessonContent></span>}
          {h.security === 4 && <span>{t('At Security IV, a commander takes over the finale.')} <LessonText>One piece of ice starts rezzed.</LessonText></span>}
        </div>
        {playable !== 4 && <p>{t('Win a finale on Security {current} to unlock Security {next}.',
          { current: levels[playable - 1], next: levels[playable] })}</p>}
        <button className="primary" onClick={close}>{t('Done')}</button>
      </section>
    </Modal>}
  </>
}

export function Crew({ h, c, runner, level }: {
  h: Heist; c: Collection; runner: (r: RunnerKey) => void; level: (s: Security) => void
}) {
  const { t, runnerName } = useHeistText()
  const next = c.unlocked.length === signatures.length && challenge(c, h)
  const first = trainingRaid(h)
  return <div className="raidCrew" data-first={first || undefined}>
    <RunnerPicker h={h} runner={runner} collection={c} />
    {!first && <SecurityPicker h={h} playable={maxSecurity(c)} level={level} />}
    {next && <button className="raidNextRunner" onClick={() => runner(next.runner)}>
      {runnerName(next.runner)} · {next.cleared}/{Object.keys(corps).length} {t('Corp factions cleared on')} {levels[h.security - 1]} <Glyph name="swap" />
    </button>}
  </div>
}

function Outcome({ site, payload }: { site: Site; payload?: Heist['payload'] }) {
  const { t, kitName } = useHeistText()
  const art = useCardArt()
  const { result, system, job } = site
  const owned = result === 'stolen', closed = result === 'off'
  const detail = !result ? t('Skipped') : result === 'lost' ? t('Job lost') :
    (result === 'scored' ? t('Corp scored') + ' · ' : '') + kitName(site.loot)
  return <div className="raidEffect"
    data-preview={closed || (site.audit && owned) ? undefined : art(cards[systemId(system, owned ? 'hardware' : 'upgrade')].art)}
    data-side={closed ? 'off' : owned ? 'runner' : 'corp'}>
    <span className="raidStamp" style={{backgroundImage: `url("${sitePainting(job)}")`}}>
      <Glyph name={systemIcons[system]} />
    </span>
    <span><strong>{site.audit && owned ? payloadText(payload, t) : t(systems[system].name)}</strong>
      <small>{t(owned ? 'Stolen' : closed ? 'Offline' : 'Corp')}</small>
      <span>{t(missionName(site))} · {detail}</span>
    </span>
  </div>
}

export function Network({ h, summary, compact }: { h: Heist; summary?: boolean; compact?: boolean }) {
  const { t } = useLanguage()
  const active = headquartersSites(h).filter(s => summary ? h.job === 'hq' || s.result : s.result !== 'off')
  if (summary) return <div className="raidNetwork">{active.map(s => <Outcome key={s.job} site={s} payload={h.payload} />)}</div>
  return <div className="raidNetwork">
    {active.map(({ system, result, audit }) => {
      const owned = result === 'stolen'
      if (audit && owned) return <div className="raidWatch" key={system}><Glyph name="check" />{payloadText(h.payload, t)}</div>
      const id = systemId(system, owned ? 'hardware' : 'upgrade')
      const index = active.filter(s => s.result !== 'stolen').findIndex(s => s.system === system)
      return <div className="raidSystem" key={system} data-side={owned ? 'runner' : 'corp'}>
        <HeistCard id={id} note={owned ? t('Installed · Hardware') : raidServer(corpLanes[index], t) + ' · ' + t('Upgrade')}
          tipKey={compact ? (owned ? shortPower[system] : shortThreat[system]) : (owned ? systems[system].boon : systems[system].threat)} />
      </div>
    })}
  </div>
}

function Relay({ h, borrow }: { h: Heist; borrow?: (id: string) => void }) {
  const { t, kitName } = useHeistText()
  const guards = h.dossier?.ice && relayGuards(h.dossier.ice)
  const loan = borrow && (prepKit(h).rig[0] ?? raidBreaker(h))
  if (!guards && !borrow) return null
  return <section className="relayLoan">
    {borrow && <label>{t((h.edition ?? 0) >= 13 ? 'Breaker in hand · pay to install' : 'Borrow a breaker')}
      <Select value={loan} onChange={e => borrow(e.target.value)}>
        {runnerFor(h).breakers.map((id, i) => <option key={id} value={id}>
          {kitName(id)} · {t(catalogKey(['Barrier', 'Code gate', 'Sentry'][i]))}
        </option>)}
      </Select>
    </label>}
    {guards && <span>{t('HQ ·')} {t(guards.hq)} / {t('R&D')} · {t(guards.rd)}</span>}
  </section>
}

function Warehouse({ h, site, opening }: { h: Heist; site: Site; opening: ReactNode }) {
  const language = useHeistText()
  const { t } = language
  const [details, show] = useState(false)
  const system = systems[site.system]
  return <>
    <div className="raidTarget">
      <SiteScene job={site.job} />
      <small>{t(missionName(site))}</small>
      <h2>{t('Breach in order')}</h2>
      <div className="warehousePath">
        <span><Glyph name="archives" /><b>{t('Archives')}</b>{t('Corp’s discard pile')}</span>
        <Glyph name="arrow" />
        <span><Glyph name="hq" /><b>{t('HQ')}</b>{t('Corp’s hand')}</span>
      </div>
    </div>
    <div className="raidSteps">
      <p className="warehouseGoal">{t('Run each server to reach its cards. Separate turns count.')}</p>
      <div className="raidRewards">
        <HeistCard h={h} id={site.loot} unlock={site.loot} note={t('Loot on win')} />
      </div>
      <p className="warehouseLoss">{t('At {n} Corp points, the raid ends without loot. A flatline ends the heist.', { n: raidCorpGoal })}</p>
      <button className="raidMore" aria-label={t("Warehouse details · Optional bonus & starting hand")} aria-haspopup="dialog" onClick={() => show(true)}>
        <Glyph name="info" /> {t('Optional bonus & starting hand')} <Glyph name="chevron" />
      </button>
    </div>
    {details && <Modal label={t("Warehouse details")} close={() => show(false)}>
      <section className="warehouseDetails">
        <small>{t('Warehouse · Optional bonus')}</small>
        <h2>{t('Cash or hardware?')}</h2>
        <p>{t('A win without {system} gives you', { system: t(system.name) })} <b>+{safeExitCredits}{t('₡ in the finale')}</b>.</p>
        <div className="raidSystem">
          <HeistCard id={prizeId(site)} note={t('Server 1 · Agenda')} tipKey={system.boon} />
        </div>
        <p>{t('If stolen before the raid ends,')} {t(system.name)} {t('starts installed in later games instead.')}</p>
        <p>{lootSwap(h, site.loot, language)}</p>
        {opening}
        <p><LessonText>HQ breaches reveal the finale plan. R&D breaches reveal the main ice type.</LessonText></p>
      </section>
    </Modal>}
  </>
}

function Objective({ h, active, preview }: { h: Heist; active: boolean; preview?: boolean }) {
  const { t } = useLanguage()
  const site = raid(h)!
  const { job } = site
  return <div className="raidTarget" inert={!active}>
    {active && <SiteScene job={job} />}
    <small>{preview ? t('Preview {name}', { name: t(missionName(site)) }) + ' · ' + t('Raid') + ' ' + h.stage : t(missionName(site))}{urgentAudit(h, site) && ' ' + t('· Urgent')}{site.contract && ' · ' + network[site.contract].person}
      <span><Glyph name={job === 'relay' ? 'lock' : 'corp'} /> {schedule(h, job, t)}</span>
    </small>
    <h2><LessonText>{missionGoal(site)}</LessonText></h2>
    {job === 'switchyard' && <span><LessonText>Any order. Two pieces of ice protect Server 1.</LessonText></span>}
    {job === 'skyhook' && <span><LessonText>Any number of turns. Two pieces of ice protect Server 1.</LessonText></span>}
    {job === 'sluice' && <span><LessonText>Server 1 has two pieces of ice. Server 2 has one.</LessonText></span>}
    {job === 'vault' && <span><LessonText>Two pieces of ice protect Server 1. Servers 2 and 3 have one each.</LessonText></span>}
    {job === 'evidence' && site.audit && <span><LessonText>{urgentAudit(h, site)
      ? 'The agenda in Server 1 starts with 2 advancement counters.' : 'Server 1 starts with an agenda.'}</LessonText></span>}
  </div>
}

function RaidTerms({ h, active, collection, borrow }: {
  h: Heist; active: boolean; collection: Collection; borrow?: (id: string) => void
}) {
  const { t, kitName } = useHeistText()
  const site = raid(h)!
  const { system, job } = site
  const random = pinnedOpening(h)
  const patch = random && probeHost(h)
  const { name, boon } = systems[system]
  const lane = prizeLane(site)
  const remote = lane === 'remote1'
  const guard = theftWarning(h, site, undefined, t)
  const wall = raidGuard(h, site)
  const fresh = !collection.unlocked.includes(site.loot)
  const prize = site.audit ? <div className="raidEffect" data-side="runner">
    <Glyph name="archives" />
    <span><strong><LessonText>Optional · Audit agenda</LessonText></strong>
      <span>{!site.contract && <><LessonContent>{bonusText(site, t)}</LessonContent>{' '}</>}<LessonContent>{payloadText(undefined, t)}</LessonContent>.</span></span>
  </div> : <div className="raidSystem" data-side="runner">
    <HeistCard id={prizeId(site)} tipKey={boon}
      note={site.contract ? t('Hardware') + ' ' + t('· This heist')
        : t('Optional') + ' · ' + raidServer(lane, t) + ' · ' + t(remote ? 'Steal for hardware' : 'Trash for hardware')} />
  </div>
  return <div className="raidTerms" inert={!active}>
    {job === 'relay' && <Relay h={h} borrow={borrow} />}
    {!random && site.contract && ['courier', 'technician'].includes(site.contract) &&
      <span className="raidWatch">{t('Your contact puts the bonus breaker in hand. Pay to install it.')}</span>}
    {site.contract === 'dockworker' && <span className="raidWatch"><span><LessonText>HQ and Archives start with copies of the same ice.</LessonText></span></span>}
    {patch && <span className="raidWatch">{t('Ghost Probe · Active while')} {kitName(patch)} {t('is installed.')}</span>}
    <div className="raidRewards">
      <HeistCard h={h} id={site.loot} unlock={site.loot} note={t(fresh ? 'Loot · New' : 'Loot · Owned')} />
      {site.contract ? <ContactBonus c={collection} id={site.contract} prize={prize}
        inDeck={h.lender === site.contract && h.sideboard?.includes(network[site.contract].card)} /> : prize}
    </div>
    {wall && <span className="raidGuard">{wall.id ? <CardLink id={wall.id} note={t('Rezzed') + ' ' + t(wall.type)} /> : <LessonContent>{t('Ice') + ' · ' + t('Rezzed') + ' ' + t(wall.type)}</LessonContent>}</span>}
    <p className="raidPayout">{site.audit ? <LessonText>Win without stealing the agenda</LessonText> : <>{t('Win without')} {t(name)}</>} · <b>+{safeExitCredits}{t('₡ in the finale')}</b></p>
    {guard && <span className="guardCost">{t('On theft ·')} <LessonContent>{guard}</LessonContent></span>}
    {canDraft(h) ? <p className="raidCarry">{t('Win · Site loot or a trial kit')}</p> :
      !random && <p className="raidCarry">{t('Loot starts in hand next job.')}</p>}
  </div>
}

export function Briefing({ h, choices, collection, target, choose, borrow, intel, opening, invite, preview, trace }: {
  h: Heist; choices: Site[]; collection: Collection; target?: Prep; choose?: (p: Prep) => void; borrow?: (id: string) => void
  intel: ReactNode; opening: ReactNode; invite?: ReactNode; preview: Heist[]; trace: (path: Prep[]) => void
}) {
  const { t } = useLanguage()
  const [reading, read] = useState(false)
  const site = raid(h)!
  const focus = preview.at(-1)
  const first = !focus && trainingRaid(h) && boardRaid(h) && h.job === 'warehouse'
  const previous = h.sites!.filter(s => s.result)
  const count = raidCount(h)
  const perfect = h.security >= 3 && previous.length > 0 && previous.every(s => s.result === 'stolen') && !collection.perfect.includes(h.signature)
  // Compare the available routes at their natural size. Only the selected
  // one owns a moving scene, and the map and scroll panes stay mounted.
  const plans = focus ? [focus] : choices.map(({ job }) => job === h.job ? h : { ...h, job, first: h.stage === 1 ? job : h.first })
  return <div className="raidLayout" data-first={first || undefined}>
    <section className="raidMenu" aria-label={t('New Angeles')}>
      {invite}
      <RaidMap h={h} choices={choices} collection={collection} target={target} choose={choose} preview={preview} trace={trace} />
      <div className="mapEdge">
        <div className="routeRail" aria-live="polite">
          <RouteNotice h={focus ?? h} committed={!choose} />
          <Response h={h} planning />
        </div>
        {perfect && <span className="raidWatch">{t('Perfect heist ·')} {previous.length}/{count} {t('raid bonuses secured.')}</span>}
        {previous.length ? <FinaleIntel h={h} open={() => read(true)} /> : !first &&
          <div className="mapScout">
            <Readout className="heistTipLink" label={t('Scout HQ')} help={t('Breach HQ to learn the Corp’s plan for the finale.')}>
              <Glyph name="hq" /> {t('HQ reveals finale plan')}</Readout>
            <Readout className="heistTipLink" label={t('Scout R&D')} help={t('Breach R&D to learn which type of ice accounts for 11 of the 15 pieces of ice in the finale deck.')}>
              <Glyph name="rd" /> {t('R&D reveals main ice')}</Readout>
          </div>}
        {reading && <Modal label={t('Finale intel')} close={() => read(false)}>{intel}</Modal>}
      </div>
    </section>
    {first ? <section className="raidPreview">
      <Warehouse h={h} site={site} opening={opening} />
    </section> : <section className="raidPreview" aria-live="polite">
      <div className="raidVariants raidObjectives">
        {plans.map(plan => <Objective key={plan.job} h={plan} active={plan.job === (focus ?? h).job} preview={!!focus} />)}
      </div>
      <div className="raidSteps">
        <div className="raidVariants">
          {plans.map(plan => <RaidTerms key={plan.job} h={plan} active={plan.job === (focus ?? h).job} collection={collection} borrow={focus ? undefined : borrow} />)}
        </div>
        {!focus && opening}
      </div>
    </section>}
  </div>
}

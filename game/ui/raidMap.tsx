import { useLanguage } from './i18n/language.tsx'
import { nextHeist, raid, raidCount, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type Site } from '../heist/model.ts'
import { bridgeUsed, district, districts, finalSites, freightCredits, gridStrength, localLift, nextChoices, hasRoutes, routePosition } from '../heist/routes.ts'
import { systems } from '../heist/systems.ts'
import { deadline, raidCorpGoal } from '../heist/timing.ts'
import { pinnedOpening, safeExitCredits } from '../heist/rules.ts'
import { canDraft } from '../heist/drafts.ts'
import { network } from '../heist/contacts.ts'
import { missionGoal, missionName, payloadText } from './heistContracts.tsx'
import { shortPower, shortThreat } from './heistSymbols.ts'
import { lootSwap, useHeistText } from './heistCards.tsx'
import { iceName } from './heistIntel.tsx'
import { Glyph } from './icons.tsx'
import { Readout } from './table/Readout.tsx'
import { CityScene } from './art/CityScene.tsx'
import './raidMap.css'

const icons = {
  warehouse: 'archives', lab: 'rd', evidence: 'folder', exchange: 'credits', relay: 'sound', vault: 'heist', switchyard: 'swap', skyhook: 'runner', sluice: 'archives',
} as const

// The landmark row has three centered labels. Two-stop rows flank the route.
function point(h: Heist, site: Site) {
  const { stage, bank } = routePosition(h, site)
  const region = district(h)
  const triple = districts[region].row === stage
  const inset = triple ? 17 : region === 'river' ? [0, 29, 32, 30][stage] : 32
  return { x: bank === 'center' ? 50 : bank === 'left' ? inset : 100 - inset, y: 109 - stage * 28 + (triple && stage === 3 ? 3 : 0), bank, triple }
}

function marker(h: Heist, site: Site) {
  const { x, y, bank, triple } = point(h, site)
  return { 'data-bank': bank, 'data-triple': triple || undefined, style: { left: x + '%', '--map-y': y + '%' } }
}

export function schedule(h: Heist, job: Prep, t: (key: string) => string) {
  const turns = deadline({ edition: h.edition, job })
  return turns === undefined ? t('Corp wins at {n} points').replace('{n}', String(raidCorpGoal)) : t('{n} Runner turns').replace('{n}', String(turns))
}

function Report({ h, site }: { h: Heist; site: Site }) {
  const { t, kitName } = useHeistText()
  const { result, audit, system } = site
  const spec = systems[system]
  const owned = result === 'stolen', closed = result === 'off'
  const status = owned ? (audit ? (h.payload === 'sell' ? 'Sold' : 'Published') : t('{name} stolen').replace('{name}', t(spec.name)))
    : closed ? '+' + safeExitCredits + '₡' : result === 'lost' ? 'Job lost' : 'Corp scored'
  const credits = t('+{n}₡ in the finale.').replace('{n}', String(safeExitCredits))
  const help = (result === 'lost' ? t('No loot.') : t('Loot') + ' · ' + kitName(site.loot) + '.') + ' ' +
    (owned ? audit ? payloadText(h.payload, t) + '. ' + t('The system is offline.') : t(spec.boon)
      : closed ? t('{name} is offline.').replace('{name}', t(spec.name)) + ' ' + credits
      : (result === 'scored' ? credits + ' ' : '') + t('Corp') + ' · ' + t(spec.name) + '. ' + t(spec.threat))
  return <div className="raidMarker" {...marker(h, site)} data-state={owned ? 'taken' : closed ? 'off' : 'corp'}>
    <Readout className="mapPin" label={t(missionName(site)) + ' · ' + t(status)} help={help}>
      <span className="pinBeacon"><Glyph name={owned || closed ? 'check' : 'corp'} /></span>
      <span className="pinCallout"><strong>{t(missionName(site))}</strong><span>{t(status)}</span></span>
    </Readout>
  </div>
}

// Draw the consequences of the selection. Unselected approaches stay
// visible until entry. On the last leg the other district feeds HQ.
function Traces({ h, entries }: { h: Heist; entries: Site[] }) {
  const current = raid(h)!
  const visited = h.sites!.filter(s => s.result)
  const targets = nextChoices(h)
  const exits = finalSites(h)
  const region = district(h)
  const mouth = { x: 50, y: 103 }
  const tower = { x: 50, y: region === 'floodplain' ? 6 : 9 }
  function edge(from: Site | undefined, to: Site | undefined, state: 'live' | 'past' | 'future' | 'skip' | 'branch') {
    const a = from ? point(h, from) : mouth
    const b = to ? point(h, to) : tower
    const mid = (a.y + b.y) / 2
    const crosses = region === 'river' && (a.x - 50) * (b.x - 50) < 0
    const bend = region === 'underway' ? `V${mid + 4} L${b.x} ${mid - 4} V` :
      region === 'beanstalk' ? `L${b.x} ` : `C${a.x} ${mid} ${b.x} ${mid} ${b.x} `
    const path = `M${a.x} ${a.y}${bend}${b.y}`
    return <g key={(from?.job ?? 'start') + (to?.job ?? 'hq')} data-state={state} data-crossing={crosses || undefined}>
      <path d={path} /><path d={path} />
      {state === 'live' && <path d={path} pathLength="100" />}
      {crosses && <path className="riverArrow" d={b.x > a.x ? 'M48.9 ' + (mid - 1.4) + ' l2 .9 -1.6 2.2' :
        'M51.1 ' + (mid - 1.4) + ' l-2 .9 1.6 2.2'} />}
    </g>
  }
  return <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="cityTraces" aria-hidden="true">
    {hasRoutes(h) ? <>
      {visited.map((s, i) => edge(visited[i - 1], s, 'past'))}
      {entries.map(s => edge(visited.at(-1), s, current === s ? 'live' : 'branch'))}
      {targets.map(s => edge(current, s, 'future'))}
      {h.stage === 1 && targets.map(s =>
        nextChoices(nextHeist(h, undefined, undefined, s.job)).map(t => edge(s, t, 'future')))}
      {exits.map(s => edge(s, undefined, h.stage === 3 ? current === s ? 'live' : 'skip' :
        h.stage === 2 && !targets.includes(s) ? 'skip' : 'future'))}
    </> : h.sites!.map(s => edge(s, undefined, s === current ? 'live' : 'future'))}
  </svg>
}

export function RouteNotice({ h, committed }: { h: Heist; committed: boolean }) {
  const { t, locale } = useLanguage()
  const last = h.stage === raidCount(h)
  const next = nextChoices(h)
  const region = district(h)
  const locked = h.stage === 2 && next.length === 1
  const other = (last || locked) && finalSites(h).find(s => s.job !== h.job && !next.includes(s))
  const weakened = (last ? raid(h) : next[0])?.grid
  if (other) return <div className="skippedSystem">
    <small>{localLift(h) ? t('Lift +{n}₡ in finale').replace('{n}', String(freightCredits)) + (locked ? ' → ' + t('{name} only').replace('{name}', t(missionName(next[0]))) : '') :
      locked ? t(region === 'underway' ? 'Through line' : 'River crossing') + ' → ' + t('{name} only').replace('{name}', t(missionName(next[0]))) :
      (bridgeUsed(h) ? t('Crossing spent') : t('{name} skipped').replace('{name}', t(missionName(other))))} {t('· Corp gets')} {t(systems[other.system].name)}</small>
    <span>{t(systems[other.system].threat)}</span>
    {weakened && other.grid && <span>{t('Finale strength ·')} {t(iceName(weakened))} −{gridStrength} · {t(iceName(other.grid))} +{gridStrength}</span>}
  </div>
  if (committed) return <div className="raidInstruction">
    <small>{t('In progress')}</small>
    <span>{t(missionName(raid(h)!))}{next.length === 1 && ' → ' + t(missionName(next[0]))}</span>
  </div>
  if (h.attempt === 1 && hasRoutes(h)) return <div className="raidInstruction">
    <small>{t('Raid')} {h.stage + 1}</small>
    <span>{new Intl.ListFormat(locale, { type: 'disjunction' }).format(next.map(missionName).map(t))}</span>
  </div>
  const opening = h.stage === 1
  const label = {
    underway: opening ? 'Transfers' : 'Junction',
    beanstalk: opening ? 'Lifts' : 'Transfer',
    floodplain: 'Spillways',
    river: hasRoutes(h) ? 'One crossing' : 'New Angeles',
  }
  const hint = {
    underway: opening ? (h.job === 'switchyard' ? 'Raid 2 determines the last stop.' :
      t('{name} next, then either final raid.').replace('{name}', t(missionName(next[0])))) : 'Both final raids available.',
    beanstalk: opening ? t('Local lift · One exit and +{n}₡ in the finale. Skyhook · Two exits.').replace('{n}', String(freightCredits)) : 'Both exits available.',
    floodplain: opening ? 'Raid 2 connects Sluice and the nearer gate.' : 'The far gate is offline.',
    river: opening ? 'Available on raid 2 or 3.' : 'Both final raids available.',
  }
  return <div className="raidInstruction">
    <small>{t(label[region])}</small>
    <span>{t(hasRoutes(h) ? hint[region] : 'The Corp keeps the skipped system.')}</span>
  </div>
}

export function RaidMap({ h, choices, collection, target, choose }: {
  h: Heist; choices: Site[]; collection: Collection; target?: Prep; choose?: (p: Prep) => void
}) {
  const language = useHeistText()
  const { t, kitName } = language
  const jobs = h.sites!
  const current = raid(h)!
  const last = h.stage === raidCount(h)
  const onward = nextChoices(h)
  const routed = hasRoutes(h)
  const feeds = finalSites(h)
  const region = district(h)
  const served = (s: Site) => {
    if (!routed) return false
    const { stage } = routePosition(h, s)
    return stage < h.stage || (!choose && !last && stage === h.stage && s !== current)
  }
  const future = (s: Site) => !s.result && !served(s) && !choices.includes(s)
  const first = trainingRaid(h) && routed

  function pin(s: Site) {
    const selected = current === s
    const available = choices.includes(s)
    const past = served(s)
    const { stage } = routePosition(h, s)
    const offline = !past && !available && routed &&
      (stage === 3 ? !feeds.includes(s) : stage === 2 && !onward.includes(s))
    const blocked = !offline && !past && !available && (last || (h.stage === 2 && !onward.includes(s)))
    const corp = blocked || (last && !selected && !past && !offline)
    const state = selected ? 'live' : past || offline ? 'passed' : available ? 'available' : corp ? 'skip' : 'later'
    const spec = systems[s.system]
    const contact = s.contract && network[s.contract].name
    const label = missionName(s)
    const newCard = !collection.unlocked.includes(s.loot)
    const shift = offline ? '' : corp ? '+' + gridStrength : last || (h.stage === 2 && onward.length === 1) ? '−' + gridStrength : ''
    const detail = <span className="siteReport">
      <span>{offline ? t('Disconnected · System offline') : past ? t('Bypassed · System offline') : blocked ? t('Cut off on this route · Corp upgrade') :
        (selected ? t(choose ? 'Selected' : 'In progress') : available ? t('Available now') : t('Raid') + ' ' + stage) + ' · ' + schedule(h, s.job, t)}{urgentAudit(h, s) && ' ' + t('· Advanced project')}</span>
      <span>{t(missionGoal(s))}</span>
      <span>{t('Loot ·')} {kitName(s.loot)}{newCard && ' ' + t('· New signature')}
        {available && !first && pinnedOpening(h) && !canDraft(h) && <><br />{lootSwap(h, s.loot, language)}</>}
      </span>
      <span>{contact && t(contact) + ' · '}{s.audit ? payloadText(undefined, t) : t(spec.name) + ' · ' + t(shortPower[s.system])}</span>
      {!past && !offline && <span>{t(routed && stage < 3 ? 'If lost or scored' : 'Corp')} · {t(shortThreat[s.system])}</span>}
      {s.job === 'relay' && !h.dossier?.ice && <span>{t('HQ and R&D have consecutive ice types in the cycle barrier → code gate → sentry → barrier.')}</span>}
      {s.job === 'exchange' && <span>{t('Extra accesses and repeat visits count.')}</span>}
      {s.grid && !offline && <span>{t(iceName(s.grid))} {t('in the finale · −')}{gridStrength} {t('strength if raided, +')}{gridStrength} {t('if skipped.')}
        {' '}{t('The Corp keeps the skipped system.')}</span>}
    </span>
    const lead = !past && !offline && !blocked && (s.contract || (target === s.job && !available))
    return <div key={s.job} className="raidMarker" {...marker(h, s)} data-state={state}>
      <Readout className="mapPin" label={t(label)} help={detail} aria-pressed={available && choose ? selected : undefined}
        open={!selected && available && choose ? () => choose(s.job) : undefined}>
        <span className="pinBeacon"><Glyph name={blocked ? 'lock' : past || offline ? 'close' : icons[s.job]} /></span>
        <span className="pinCallout">
          <strong>{t(label)}{urgentAudit(h, s) && <> <Glyph name="interrupt" /></>}</strong>
          {(!first || selected) && <span>{offline ? t('Offline') : past ? t('Bypassed') : blocked ? t(spec.name) : <>{kitName(s.loot)}{newCard && !first && <i aria-label={t("New signature")} />}</>}</span>}
          {s.grid && !offline && <b className="gridFeed" data-shift={shift[0]}><Glyph name="runner" />
            {t(iceName(s.grid))}{shift && ' ' + shift}</b>}
          {lead && <small>{t(contact || 'Lead')}</small>}
        </span>
      </Readout>
    </div>
  }

  return <div className="raidMap" data-first={first || undefined} data-light={region === 'river' ? h.attempt % 2 ? 'dawn' : 'dusk' : region}>
    <CityScene district={region} attempt={h.attempt} />
    <Traces h={h} entries={choices} />
    <div className="mapTower"><Glyph name="corp" /><span>{t('Finale')}</span></div>
    <div className="raidChoices" role="group" aria-label={t(h.stage === 1 ? 'First raid' : last ? 'Last raid' : 'Next raid')}>
      {jobs.filter(s => choices.includes(s)).map(pin)}
    </div>
    <div role="group" aria-label={t("Ahead on this route")}>{jobs.filter(future).map(pin)}</div>
    <div className="raidLog" role="group" aria-label={t("Finished raids")}>
      {jobs.map(s => s.result && <Report key={s.job} h={h} site={s} />)}
    </div>
    {jobs.filter(s => !s.result && served(s)).map(pin)}
  </div>
}

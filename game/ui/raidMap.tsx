import { nextHeist, raid, raidCount, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type Site } from '../heist/model.ts'
import { bridgeUsed, district, districts, finalSites, freightCredits, gridStrength, localLift, nextChoices, hasRoutes, routeChoices, routePosition } from '../heist/routes.ts'
import { systems } from '../heist/systems.ts'
import { deadline, raidCorpGoal } from '../heist/timing.ts'
import { safeExitCredits } from '../heist/rules.ts'
import { network } from '../heist/contacts.ts'
import { missionGoal, missionName, payloadText } from './heistContracts.tsx'
import { shortPower, shortThreat } from './heistSymbols.ts'
import { title } from './heistCards.tsx'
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

export function schedule(h: Heist, job: Prep) {
  const turns = deadline({ edition: h.edition, job })
  return turns === undefined ? 'Corp wins at ' + raidCorpGoal + ' points' : turns + ' Runner turns'
}

function Report({ h, site }: { h: Heist; site: Site }) {
  const { result, audit, system } = site
  const spec = systems[system]
  const owned = result === 'stolen', closed = result === 'off'
  const status = owned ? (audit ? (h.payload === 'sell' ? 'Sold' : 'Published') : spec.name + ' stolen')
    : closed ? '+' + safeExitCredits + '₡' : result === 'lost' ? 'Job lost' : 'Corp scored'
  const help = (result === 'lost' ? 'No loot. ' : 'Loot · ' + title(site.loot) + '. ') +
    (owned ? audit ? payloadText(h.payload) + '. The system is offline.' : spec.boon
      : closed ? spec.name + ' is offline. +' + safeExitCredits + '₡ in the finale.'
      : (result === 'scored' ? '+' + safeExitCredits + '₡ in the finale. ' : '') + 'Corp · ' + spec.name + '. ' + spec.threat)
  return <div className="raidMarker" {...marker(h, site)} data-state={owned ? 'taken' : closed ? 'off' : 'corp'}>
    <Readout className="mapPin" label={missionName(site) + ' · ' + status} help={help}>
      <span className="pinBeacon"><Glyph name={owned || closed ? 'check' : 'corp'} /></span>
      <span className="pinCallout"><strong>{missionName(site)}</strong><span>{status}</span></span>
    </Readout>
  </div>
}

// Draw the consequences of the selection. Unselected approaches stay
// visible until entry. On the last leg the other district feeds HQ.
function Traces({ h }: { h: Heist }) {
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
      {routeChoices(h).map(s => edge(visited.at(-1), s, current === s ? 'live' : 'branch'))}
      {targets.map(s => edge(current, s, 'future'))}
      {h.stage === 1 && targets.map(s =>
        nextChoices(nextHeist(h, undefined, undefined, s.job)).map(t => edge(s, t, 'future')))}
      {exits.map(s => edge(s, undefined, h.stage === 3 ? current === s ? 'live' : 'skip' :
        h.stage === 2 && !targets.includes(s) ? 'skip' : 'future'))}
    </> : h.sites!.map(s => edge(s, undefined, s === current ? 'live' : 'future'))}
  </svg>
}

export function RouteNotice({ h }: { h: Heist }) {
  const last = h.stage === raidCount(h)
  const next = nextChoices(h)
  const region = district(h)
  const locked = h.stage === 2 && next.length === 1
  const other = (last || locked) && finalSites(h).find(s => s.job !== h.job && !next.includes(s))
  if (other) return <div className="skippedSystem" aria-live="polite">
    <small>{localLift(h) ? 'Lift +' + freightCredits + '₡ at HQ' + (locked ? ' → ' + missionName(next[0]) + ' only' : '') :
      locked ? (region === 'underway' ? 'Through line' : 'Cross now') + ' → ' + missionName(next[0]) + ' only' :
      (bridgeUsed(h) ? 'Crossing spent' : 'Skip ' + missionName(other))} · Corp gets {systems[other.system].name}</small>
    <span>{systems[other.system].threat}</span>
  </div>
  const opening = h.stage === 1
  const label = {
    underway: opening ? 'Transfers' : 'Junction',
    beanstalk: opening ? 'Lifts' : 'Transfer',
    floodplain: 'Spillways',
    river: trainingRaid(h) ? 'Upriver' : hasRoutes(h) ? 'One river crossing' : 'New Angeles',
  }
  const hint = {
    underway: opening ? 'At Switchyard, pick a line for both remaining jobs. Locals split after raid 2.' : 'This train reaches either final job.',
    beanstalk: opening ? 'Local lift · +' + freightCredits + '₡ at HQ, one exit. Skyhook opens both.' :
      'Skyhook opens both exits. A local lift pays +' + freightCredits + '₡ at HQ.',
    floodplain: opening ? 'Raid 2 connects Sluice and the near gate. The far gate goes dark.' :
      'The far gate is offline. The Corp keeps the connected system you skip.',
    river: trainingRaid(h) ? 'Start at Warehouse. Choose one job per row on the way to the finale.' : opening ?
      'One job per row. Finale ice strength · Raided −' + gridStrength + ' / Skipped +' + gridStrength :
      h.attempt === 1 ? 'Both final jobs are open. The Corp keeps the one you skip.' :
      'Same bank · Both final jobs stay open.',
  }
  return <div className="raidInstruction" aria-live="polite">
    <small>{label[region]}</small>
    <span>{hasRoutes(h) ? hint[region] : 'The Corp keeps the skipped system.'}</span>
  </div>
}

export function RaidMap({ h, collection, target, choose }: {
  h: Heist; collection: Collection; target?: Prep; choose?: (p: Prep) => void
}) {
  const jobs = h.sites!
  const current = raid(h)!
  const last = h.stage === raidCount(h)
  const choices = routeChoices(h)
  const onward = nextChoices(h)
  const routed = hasRoutes(h)
  const feeds = finalSites(h)
  const region = district(h)
  const served = (s: Site) => routed && routePosition(h, s).stage < h.stage
  const future = (s: Site) => !s.result && !served(s) && !choices.includes(s)

  function pin(s: Site) {
    const selected = current === s
    const available = choices.includes(s)
    const past = served(s)
    const { stage } = routePosition(h, s)
    const offline = !past && !available && routed &&
      (stage === 3 ? !feeds.includes(s) : stage === 2 && !onward.includes(s))
    const blocked = !offline && !past && !available && (last || (h.stage === 2 && !onward.includes(s)))
    const corp = blocked || (last && !selected && !past && !offline)
    const state = selected ? 'live' : past || offline ? 'passed' : corp ? 'skip' : available ? 'available' : 'later'
    const spec = systems[s.system]
    const contact = s.contract && network[s.contract].name
    const label = missionName(s)
    const newCard = !collection.unlocked.includes(s.loot)
    const shift = offline ? '' : corp ? '+' + gridStrength : last || (h.stage === 2 && onward.length === 1) ? '−' + gridStrength : ''
    const detail = <span className="siteReport">
      <span>{offline ? 'Disconnected · System offline' : past ? 'Bypassed · System offline' : blocked ? 'Cut off on this route · Corp upgrade' :
        (routed ? 'Raid ' + stage + ' · ' : '') + schedule(h, s.job)}{urgentAudit(h, s) && ' · Advanced project'}</span>
      <span>{missionGoal(s)}</span>
      <span>Loot · {title(s.loot)}{newCard && ' · New signature'}</span>
      <span>{contact && contact + ' · '}{s.audit ? payloadText(undefined) : spec.name + ' · ' + shortPower[s.system]}</span>
      {!past && !offline && <span>{routed && stage < 3 ? 'If lost or scored' : 'Corp'} · {shortThreat[s.system]}</span>}
      {s.grid && !offline && <span>{iceName(s.grid)} in the finale · −{gridStrength} strength if raided, +{gridStrength} if skipped.
        {' '}The Corp keeps the skipped system.</span>}
    </span>
    const lead = !past && !offline && !blocked && (s.contract || (target === s.job && !available))
    return <div key={s.job} className="raidMarker" {...marker(h, s)} data-state={state}>
      <Readout className="mapPin" label={label} help={detail} aria-pressed={available ? selected : undefined}
        open={available && choose ? () => choose(s.job) : undefined}>
        <span className="pinBeacon"><Glyph name={blocked ? 'lock' : past || offline ? 'close' : icons[s.job]} /></span>
        <span className="pinCallout">
          <strong>{label}{urgentAudit(h, s) && <> <Glyph name="interrupt" /></>}</strong>
          <span>{offline ? 'Offline' : past ? 'Bypassed' : blocked ? spec.name : <>{title(s.loot)}{newCard && <i aria-label="New signature" />}</>}</span>
          {s.grid && !offline && <b className="gridFeed" data-shift={shift[0]}><Glyph name="runner" />
            {iceName(s.grid)}{shift && ' ' + shift}</b>}
          {lead && <small>{contact || 'Lead'}</small>}
        </span>
      </Readout>
    </div>
  }

  return <div className="raidMap" data-light={region === 'river' ? h.attempt % 2 ? 'dawn' : 'dusk' : region}>
    <CityScene district={region} attempt={h.attempt} />
    <Traces h={h} />
    <div className="mapTower"><Glyph name="corp" /><span>Finale</span></div>
    <div className="raidChoices" role="group" aria-label={h.stage === 1 ? 'First raid' : last ? 'Last raid' : 'Next raid'}>
      {jobs.filter(s => choices.includes(s)).map(pin)}
    </div>
    <div role="group" aria-label="Ahead on this route">{jobs.filter(future).map(pin)}</div>
    <div className="raidLog" role="group" aria-label="Finished raids">
      {jobs.map(s => s.result && <Report key={s.job} h={h} site={s} />)}
    </div>
    {jobs.filter(s => !s.result && served(s)).map(pin)}
  </div>
}

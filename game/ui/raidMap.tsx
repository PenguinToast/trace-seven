import { raid, raidCount, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type Site } from '../heist/model.ts'
import { bridgeUsed, gridStrength, headquartersSites, nextChoices, riverRoute, routeChoices, routePosition } from '../heist/routes.ts'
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
import './raidMap.css'

const icons = {
  warehouse: 'archives', lab: 'rd', evidence: 'folder', exchange: 'credits', relay: 'sound', vault: 'heist',
} as const

// Keep the beacons against the river, with the labels on the landward side.
function point(h: Heist, site: Site) {
  const { stage, bank } = routePosition(h, site)
  const inset = [0, 29, 32, 30][stage]
  return { x: bank === 'center' ? 50 : bank === 'left' ? inset : 100 - inset, y: 109 - stage * 28, bank }
}

function marker(h: Heist, site: Site) {
  const { x, y, bank } = point(h, site)
  return { 'data-bank': bank, style: { left: x + '%', top: y + '%' } }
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
  const exits = headquartersSites(h).filter(s => !s.result)
  const mouth = { x: 50, y: 103 }
  const tower = { x: 50, y: 9 }
  function edge(from: Site | undefined, to: Site | undefined, state: 'live' | 'past' | 'future' | 'skip' | 'branch') {
    const a = from ? point(h, from) : mouth
    const b = to ? point(h, to) : tower
    const mid = (a.y + b.y) / 2
    const crosses = (a.x - 50) * (b.x - 50) < 0
    const path = 'M' + a.x + ' ' + a.y + ' C' + a.x + ' ' + mid + ' ' + b.x + ' ' + mid + ' ' + b.x + ' ' + b.y
    return <g key={(from?.job ?? 'start') + (to?.job ?? 'hq')} data-state={state} data-crossing={crosses || undefined}>
      <path d={path} /><path d={path} />
      {state === 'live' && <path d={path} pathLength="100" />}
      {crosses && <path className="riverArrow" d={b.x > a.x ? 'M48.9 ' + (mid - 1.4) + ' l2 .9 -1.6 2.2' :
        'M51.1 ' + (mid - 1.4) + ' l-2 .9 1.6 2.2'} />}
    </g>
  }
  return <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="cityTraces" aria-hidden="true">
    {riverRoute(h) ? <>
      {visited.map((s, i) => edge(visited[i - 1], s, 'past'))}
      {routeChoices(h).map(s => edge(visited.at(-1), s, current === s ? 'live' : 'branch'))}
      {targets.map(s => edge(current, s, 'future'))}
      {h.stage === 1 && targets.map(s => {
        const bank = point(h, s).bank
        return exits.map(t => (point(h, t).bank === bank || point(h, current).bank === bank) && edge(s, t, 'future'))
      })}
      {exits.map(s => edge(s, undefined, h.stage === 3 ? current === s ? 'live' : 'skip' :
        h.stage === 2 && !targets.includes(s) ? 'skip' : 'future'))}
    </> : h.sites!.map(s => edge(s, undefined, s === current ? 'live' : 'future'))}
  </svg>
}

export function RouteNotice({ h }: { h: Heist }) {
  const last = h.stage === raidCount(h)
  const next = nextChoices(h)
  const crossing = riverRoute(h) && h.stage === 2 && next.length === 1
  const other = (last || crossing) && headquartersSites(h).find(s => !s.result && s.job !== h.job && !next.includes(s))
  if (other) return <div className="skippedSystem" aria-live="polite">
    <small>{crossing ? 'Cross now → ' + missionName(next[0]) + ' only' :
      (bridgeUsed(h) ? 'Crossing spent' : 'Skip ' + missionName(other))} · Corp gets {systems[other.system].name}</small>
    <span>{systems[other.system].threat}</span>
  </div>
  return <div className="raidInstruction" aria-live="polite">
    <small>{trainingRaid(h) ? 'Upriver' : riverRoute(h) ? 'One river crossing' : 'New Angeles'}</small>
    <span>{!riverRoute(h) ? 'The Corp keeps the skipped system.' : trainingRaid(h) ?
      'Start at Warehouse. Choose one job per row on the way to HQ.' : h.stage === 1 ?
      h.sites?.some(s => s.grid) ? 'One job per row. Finale ice strength · Raided −' + gridStrength + ' / Skipped +' + gridStrength :
      'One job per row. The Corp gets the other final system.' :
      h.attempt === 1 ? 'Both final jobs are open. The Corp keeps the one you skip.' :
      'Same bank · Both final jobs stay open.'}</span>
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
  const onRiver = riverRoute(h)
  const served = (s: Site) => onRiver && routePosition(h, s).stage < h.stage
  const future = (s: Site) => !s.result && !served(s) && !choices.includes(s)

  function pin(s: Site) {
    const selected = current === s
    const available = choices.includes(s)
    const past = served(s)
    const blocked = !past && !available && (last || (h.stage === 2 && !onward.includes(s)))
    const corp = blocked || (last && !selected && !past)
    const { stage } = routePosition(h, s)
    const state = selected ? 'live' : past ? 'passed' : corp ? 'skip' : available ? 'available' : 'later'
    const spec = systems[s.system]
    const contact = s.contract && network[s.contract].name
    const label = missionName(s)
    const newCard = !collection.unlocked.includes(s.loot)
    const shift = corp ? '+' + gridStrength : last || (h.stage === 2 && onward.length === 1) ? '−' + gridStrength : ''
    const detail = <span className="siteReport">
      <span>{past ? 'Bypassed · System offline' : blocked ? 'Cut off on this route · Corp upgrade' :
        (onRiver ? 'Raid ' + stage + ' · ' : '') + schedule(h, s.job)}{urgentAudit(h, s) && ' · Advanced project'}</span>
      <span>{missionGoal(s)}</span>
      <span>Loot · {title(s.loot)}{newCard && ' · New signature'}</span>
      <span>{contact && contact + ' · '}{s.audit ? payloadText(undefined) : spec.name + ' · ' + shortPower[s.system]}</span>
      {!past && <span>{onRiver && stage < 3 ? 'If lost or scored' : 'Corp'} · {shortThreat[s.system]}</span>}
      {s.grid && <span>{iceName(s.grid)} in the finale · −{gridStrength} strength if raided, +{gridStrength} if skipped.
        {' '}The Corp keeps the skipped system.</span>}
    </span>
    const lead = !past && (s.contract || (target === s.job && !available))
    return <div key={s.job} className="raidMarker" {...marker(h, s)} data-state={state}>
      <Readout className="mapPin" label={label} help={detail} aria-pressed={available ? selected : undefined}
        open={available && choose ? () => choose(s.job) : undefined}>
        <span className="pinBeacon"><Glyph name={blocked ? 'lock' : past ? 'close' : icons[s.job]} /></span>
        <span className="pinCallout">
          <strong>{label}{urgentAudit(h, s) && <> <Glyph name="interrupt" /></>}</strong>
          <span>{past ? 'Bypassed' : blocked ? spec.name : <>{title(s.loot)}{newCard && <i aria-label="New signature" />}</>}</span>
          {s.grid && <b className="gridFeed" data-shift={shift[0]}><Glyph name="runner" />
            {iceName(s.grid)}{shift && ' ' + shift}</b>}
          {lead && <small>{contact || 'Lead'}</small>}
        </span>
      </Readout>
    </div>
  }

  return <div className="raidMap" data-light={h.attempt % 2 ? 'dawn' : 'dusk'}>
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

import { raid, raidCount, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type Site } from '../heist/model.ts'
import { systems } from '../heist/systems.ts'
import { deadline, raidCorpGoal } from '../heist/timing.ts'
import { safeExitCredits } from '../heist/rules.ts'
import { network } from '../heist/contacts.ts'
import { missionGoal, missionName, payloadText } from './heistContracts.tsx'
import { shortPower, shortThreat } from './heistSymbols.ts'
import { title } from './heistCards.tsx'
import { Glyph } from './icons.tsx'
import { Readout } from './table/Readout.tsx'
import './raidMap.css'

// The six landmarks stay put when the route changes. Coordinates are
// percentages of the complete city painting, including on narrow screens.
const sites = {
  warehouse: { x: 22, y: 12, icon: 'archives' },
  lab: { x: 78, y: 12, icon: 'rd' },
  evidence: { x: 18, y: 43, icon: 'folder' },
  exchange: { x: 82, y: 43, icon: 'credits' },
  relay: { x: 23, y: 74, icon: 'sound' },
  vault: { x: 77, y: 74, icon: 'heist' },
} as const

export function schedule(h: Heist, job: Prep) {
  const turns = deadline({ edition: h.edition, job })
  return turns === undefined ? 'Corp wins at ' + raidCorpGoal + ' points' : turns + ' Runner turns'
}

function position({ job }: Site) {
  return { left: sites[job].x + '%', top: sites[job].y + '%' }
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
  return <div className="raidMarker" style={position(site)} data-state={owned ? 'taken' : closed ? 'off' : 'corp'}>
    <Readout className="mapPin" label={missionName(site) + ' · ' + status} help={help}>
      <span className="pinBeacon"><Glyph name={owned || closed ? 'check' : 'corp'} /></span>
      <span className="pinCallout"><strong>{missionName(site)}</strong><span>{status}</span></span>
    </Readout>
  </div>
}

export function RaidMap({ h, collection, choose }: {
  h: Heist; collection: Collection; choose?: (p: Prep) => void
}) {
  const intro = trainingRaid(h)
  const last = h.stage === raidCount(h)
  const jobs = h.sites!
  const current = raid(h)!
  return <div className="raidMap">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="cityTraces" aria-hidden="true">
      {jobs.map(s => {
        const { x, y } = sites[s.job]
        const bend = x < 50 ? 36 : 64
        const d = 'M' + x + ' ' + y + ' H' + bend + ' L50 46'
        return <g key={s.job} data-state={s === current ? 'live' : s.result ? 'past' : last ? 'skip' : undefined}>
          <path d={d} /><path d={d} />
          {s === current && <path d={d} pathLength="100" />}
        </g>
      })}
    </svg>
    <div className="mapTower"><Glyph name="corp" /><span>Finale</span></div>
    <div className="raidLog" role="group" aria-label="Finished raids">
      {jobs.map(s => s.result && <Report key={s.job} h={h} site={s} />)}
    </div>
    <div className="raidChoices" role="group" aria-label={h.stage === 1 ? 'First raid' : last ? 'Last raid' : 'Next raid'}>
      {jobs.filter(s => !s.result).map(s => {
        const selected = current === s
        const spec = systems[s.system]
        const state = selected ? 'live' : intro ? 'later' : last ? 'skip' : 'available'
        const bonus = s.audit ? payloadText(undefined) : spec.name + ' · ' + shortPower[s.system]
        const contact = s.contract && !s.audit && network[s.contract].name
        const detail = <span className="siteReport">
          <span>{schedule(h, s.job)}{urgentAudit(h, s) && ' · Advanced project'}</span>
          <span>{missionGoal(s)}</span>
          <span>Loot · {title(s.loot)}{!collection.unlocked.includes(s.loot) && ' · New signature'}</span>
          <span>{contact && contact + ' · '}{bonus}</span>
          <span>Corp · {shortThreat[s.system]}</span>
        </span>
        const badge = <>
          <span className="pinBeacon"><Glyph name={state === 'later' ? 'lock' : sites[s.job].icon} /></span>
          <span className="pinCallout">
            <strong>{missionName(s)}{urgentAudit(h, s) && <> <Glyph name="interrupt" /></>}</strong>
            {state !== 'later' && <span>{title(s.loot)}
              {!collection.unlocked.includes(s.loot) && <i aria-label="New signature" />}
              <span className="pinSystem">{s.audit ? 'Project' : spec.name}</span>
            </span>}
          </span>
        </>
        return <div key={s.job} className="raidMarker" data-state={state} style={position(s)}>
          {intro ? <span className="mapPin">{badge}</span> :
            <Readout className="mapPin" label={missionName(s)} help={detail} disabled={!choose}
              aria-pressed={selected} open={() => choose?.(s.job)}>{badge}</Readout>}
        </div>
      })}
    </div>
  </div>
}

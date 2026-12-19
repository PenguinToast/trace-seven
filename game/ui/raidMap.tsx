import { display } from './i18n/slots.ts'
import { catalogKey, type Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { nextHeist, raid, raidCount, trainingRaid, urgentAudit, type Collection, type Heist, type Prep, type Site } from '../heist/model.ts'
import { district, districts, finalSites, freightCredits, gridStrength, localLift, nextChoices, hasRoutes, routePosition } from '../heist/routes.ts'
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
  const inset = triple ? 17 : 29
  return { x: bank === 'center' ? 50 : bank === 'left' ? inset : 100 - inset, y: 109 - stage * 28 + (triple && stage === 3 ? 3 : 0), bank, triple }
}

function marker(h: Heist, site: Site) {
  const { x, y, bank, triple } = point(h, site)
  return {
    'data-bank': bank, 'data-triple': triple || undefined,
    style: { left: x + '%', '--map-y': y + '%', '--bank-width': Math.min(x, 100 - x) + 'cqw' },
  }
}

export function schedule(h: Heist, job: Prep, t: Translate) {
  const turns = deadline({ edition: h.edition, job })
  return turns === undefined ? t('Corp wins at {n} points', { n: raidCorpGoal }) : t('{n} Runner turns', { n: turns })
}

function Report({ h, site }: { h: Heist; site: Site }) {
  const { t, kitName } = useHeistText()
  const { result, audit, system } = site
  const spec = systems[system]
  const owned = result === 'stolen', closed = result === 'off'
  const status = owned ? (audit ? t(h.payload === 'sell' ? 'Sold' : 'Published') : t('{name} stolen', { name: t(spec.name) }))
    : closed ? '+' + safeExitCredits + '₡' : t(result === 'lost' ? 'Job lost' : 'Corp scored')
  const credits = t('+{n}₡ in the finale.', { n: safeExitCredits })
  const help = (result === 'lost' ? t('No loot.') : t('Loot') + ' · ' + kitName(site.loot) + '.') + ' ' +
    (owned ? audit ? payloadText(h.payload, t) + '. ' + t('The system is offline.') : t(catalogKey(spec.boon))
      : closed ? t('{name} is offline.', { name: t(spec.name) }) + ' ' + credits
      : (result === 'scored' ? credits + ' ' : '') + t('Corp') + ' · ' + t(spec.name) + '. ' + t(spec.threat))
  return <div className="raidMarker" {...marker(h, site)} data-state={owned ? 'taken' : closed ? 'off' : 'corp'}>
    <Readout className="mapPin" label={t(missionName(site)) + ' · ' + status} help={help}>
      <span className="pinBeacon"><Glyph name={owned || closed ? 'check' : 'corp'} /></span>
      <span className="pinCallout"><strong>{t(missionName(site))}</strong><span>{status}</span></span>
    </Readout>
  </div>
}

// A projection only traces public connections. The placeholder result in
// nextHeist marks which bank we came from. Never use it as an actual result.
export function routePreview(h: Heist, path: Prep[]) {
  const steps: Heist[] = []
  let from = h
  for (const job of path) {
    if (!nextChoices(from).some(site => site.job === job)) return []
    from = nextHeist(from, undefined, undefined, job)
    steps.push(from)
  }
  return steps
}

// Draw the consequences of the selection. Unselected approaches stay
// visible until entry. On the last leg the other district feeds HQ.
function Traces({ h, entries, preview }: { h: Heist; entries: Site[]; preview: Heist[] }) {
  const current = raid(h)!
  const visited = h.sites!.filter(s => s.result)
  const targets = nextChoices(h)
  const last = preview.at(-1) ?? h
  const exitChoices = nextChoices(last)
  const exits = finalSites(last)
  const region = district(h)
  const mouth = { x: 50, y: 103 }
  const tower = { x: 50, y: region === 'floodplain' ? 6 : 9 }
  function edge(from: Site | undefined, to: Site | undefined, state: 'live' | 'past' | 'future' | 'skip' | 'branch' | 'onward' | 'preview') {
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
      {targets.map(s => edge(current, s, !preview.length ? 'onward' : preview[0].job === s.job ? 'preview' : 'future'))}
      {h.stage === 1 && targets.filter(s => !preview.length || preview[0].job === s.job).map(s =>
        nextChoices(nextHeist(h, undefined, undefined, s.job)).map(end =>
          edge(s, end, end.job === last.job ? 'preview' : last.stage === 2 ? 'onward' : 'future')))}
      {exits.map(s => edge(s, undefined, last.stage === 3 ? s.job !== last.job ? 'skip' : preview.length ? 'preview' : 'live' :
        last.stage === 2 && !exitChoices.includes(s) ? 'skip' : 'future'))}
    </> : h.sites!.map(s => edge(s, undefined, s === current ? 'live' : 'future'))}
  </svg>
}

export function RouteNotice({ h, committed }: { h: Heist; committed: boolean }) {
  const { t, list } = useLanguage()
  if (!hasRoutes(h)) return <span className="raidInstruction">
    {committed ? t('In progress') : t('The Corp keeps the skipped system.')}
  </span>
  const last = h.stage === raidCount(h)
  const next = nextChoices(h)
  const region = district(h)
  const locked = h.stage === 2 && next.length === 1
  const other = (last || locked) && finalSites(h).find(s => s.job !== h.job && !next.includes(s))
  const weakened = (last ? raid(h) : next[0])?.grid
  const names = list(next.map(s => t(missionName(s))), 'disjunction')
  const steps = t('Raid') + ' ' + (h.stage + 1) + ' · ' + names
  const lift = localLift(h) && t('Lift +{n}₡ in finale', { n: freightCredits })
  if (other) {
    const system = systems[other.system]
    const power = weakened && other.grid ? t(iceName(weakened)) + ' −' + gridStrength + ' · ' + t(iceName(other.grid)) + ' +' + gridStrength : ''
    const label = [lift, locked ? t('{name} only', { name: display(names) }) : t('Finale'), power].filter(Boolean).join(' · ')
    const help = <>{t(missionName(other))} {t('· Corp gets')} {t(system.name)}. {t(system.threat)}
      {power && ' ' + t('The ice strength changes last through the finale, even if you trash the upgrade.')}</>
    return <Readout className="routeChip" localizedLabel label={label} help={help}>
      <Glyph name="branch" />{label}<Glyph name="info" />
    </Readout>
  }
  const opening = h.stage === 1
  const hint = {
    underway: opening ? (h.job === 'switchyard' ? t('Raid 2 determines the last stop.') :
      t('{name} next, then either final raid.', { name: t(missionName(next[0])) })) : t('Both final raids available.'),
    beanstalk: opening ? t('Take {site} for +{n}₡ at Headquarters and a fixed last raid. Take Skyhook to choose either last raid.',
      { site: t(missionName(next[0])), n: freightCredits }) : t('Both final raids available.'),
    floodplain: t('Raid 2 connects two final sites. The third goes offline. Neither side gets its system.'),
    river: opening ? t('One crossing') + ' · ' + t('Available on raid 2 or 3.') : t('Both final raids available.'),
  }
  const help = hint[region] + ' ' + t('The Corp keeps the skipped system.') +
    (committed ? '' : ' ' + t('Select a future site to preview the route.'))
  return <Readout className="routeChip" localizedLabel label={steps} help={help}>
    <Glyph name="branch" />{steps}<Glyph name="info" />
  </Readout>
}

export function RaidMap({ h, choices, collection, target, choose, preview, trace }: {
  h: Heist; choices: Site[]; collection: Collection; target?: Prep; choose?: (p: Prep) => void
  preview: Heist[]; trace: (path: Prep[]) => void
}) {
  const language = useHeistText()
  const { t, kitName } = language
  const jobs = h.sites!
  const current = raid(h)!
  const last = h.stage === raidCount(h)
  const onward = nextChoices(h)
  const routed = hasRoutes(h)
  const focus = preview.at(-1) ?? h
  const feeds = finalSites(focus)
  const lit = nextChoices(focus)
  const step = h.stage === 1 ? preview[0] : h
  const exits = step?.stage === 2 && nextChoices(step)
  const paths = new Map<Prep, Prep[]>()
  if (routed && choose) {
    for (const s of onward) {
      paths.set(s.job, [s.job])
      if (h.stage !== 1 || (step && step.job !== s.job)) continue
      for (const end of nextChoices(nextHeist(h, undefined, undefined, s.job))) {
        if (!paths.has(end.job)) paths.set(end.job, [s.job, end.job])
      }
    }
  }
  const region = district(h)
  const served = (s: Site) => {
    if (!routed) return false
    const { stage } = routePosition(h, s)
    return stage < h.stage || (!choose && !last && stage === h.stage && s !== current)
  }
  const future = (s: Site) => !s.result && !served(s) && !choices.includes(s)
  const first = trainingRaid(h) && routed && !preview.length

  function pin(s: Site) {
    const selected = current === s
    const focused = focus.job === s.job
    const via = preview.find(step => step.job === s.job)
    const path = paths.get(s.job)
    const available = choices.includes(s)
    const past = served(s)
    const { stage } = routePosition(h, s)
    const offline = !past && !available && routed &&
      (stage === 3 ? !feeds.includes(s) : stage === 2 && !onward.includes(s))
    const blocked = !offline && !past && !available && (last || (stage === 3 && exits && !exits.includes(s)))
    const corp = blocked || (stage === 3 && focus.stage === 3 && !focused && !past && !offline)
    const state = selected ? 'live' : via ? 'preview' : past || offline ? 'passed' :
      corp ? 'skip' : available ? 'available' : lit.includes(s) ? 'onward' : 'later'
    const spec = systems[s.system]
    const contact = s.contract && network[s.contract].person
    const label = missionName(s)
    const newCard = !collection.unlocked.includes(s.loot)
    const shift = offline ? '' : corp ? '+' + gridStrength : focus.stage === 3 || (exits && exits.length === 1) ? '−' + gridStrength : ''
    const local = region === 'beanstalk' && stage === 2 && s.job !== 'skyhook'
    const tip = !choose ? undefined : region === 'floodplain' && h.stage === 2 && available && !selected ? 'fork' :
      s.job === 'skyhook' && (path || available) ? 'lift' : undefined
    const detail = <span className="siteReport">
      <span>{offline ? t('Disconnected · System offline') : past ? t('Bypassed · System offline') : blocked ? t('Cut off on this route · Corp upgrade') :
        (selected ? t(choose ? 'Selected' : 'In progress') : available ? t('Available now') : t('Raid') + ' ' + stage) + ' · ' + schedule(h, s.job, t)}{urgentAudit(h, s) && ' ' + t('· Advanced agenda')}</span>
      <span>{t(catalogKey(missionGoal(s)))}</span>
      <span>{t('Loot ·')} {kitName(s.loot)}{newCard && ' ' + t('· New signature')}
        {available && !first && pinnedOpening(h) && !canDraft(h) && <><br />{lootSwap(h, s.loot, language)}</>}
      </span>
      <span>{contact && contact + ' · '}{s.audit ? payloadText(undefined, t) : t(spec.name) + ' · ' + t(catalogKey(shortPower[s.system]))}</span>
      {!past && !offline && <span>{t(routed && stage < 3 ? 'If lost or scored' : 'Corp')} · {t(catalogKey(shortThreat[s.system]))}</span>}
      {local && <span>{t('Lift +{n}₡ in finale', { n: freightCredits })}</span>}
      {s.job === 'relay' && !h.dossier?.ice && <span>{t('HQ and R&D have consecutive ice types in the cycle barrier → code gate → sentry → barrier.')}</span>}
      {s.job === 'exchange' && <span>{t('Extra accesses and repeat visits count.')}</span>}
      {s.grid && !offline && <span>{t('{ice} in the finale · −{n} strength if raided, +{n} if skipped.', { ice: t(iceName(s.grid)), n: gridStrength })}
        {' '}{t('The Corp keeps the skipped system.')}</span>}
    </span>
    const lead = !past && !offline && !blocked && (s.contract || (target === s.job && !available))
    return <div key={s.job} className="raidMarker" {...marker(h, s)} data-state={state} data-focus={via && focused || undefined}>
      <Readout className="mapPin" label={path ? t('Preview {name}', { name: t(label) }) : t(label)}
        localizedLabel heading={t(label)} help={detail} data-heist-tip={tip} data-heist-value={tip ? label : undefined}
        aria-pressed={path ? focused : available && choose ? selected : undefined}
        open={available && choose && (!selected || preview.length) ? () => { trace([]); choose(s.job) } :
          path && !focused ? () => trace(path) : undefined}>
        <span className="pinBeacon"><Glyph name={corp ? 'corp' : past || offline ? 'close' : icons[s.job]} /></span>
        <span className="pinCallout">
          <strong>{t(label)}{urgentAudit(h, s) && <> <Glyph name="interrupt" /></>}</strong>
          {(!first || selected) && <span>{offline ? t('Offline') : past ? t('Bypassed') : corp ? t('Corp ·') + ' ' + t(spec.name) :
            local ? '+' + freightCredits + t('₡ in finale') : <>{kitName(s.loot)}{newCard && !first && <i aria-label={t("New signature")} />}</>}</span>}
          {s.grid && !offline && <b className="gridFeed" data-shift={shift[0]}><Glyph name="runner" />
            {t(iceName(s.grid))}{shift && ' ' + shift}</b>}
          {lead && <small>{contact ?? language.phrase('Lead', 'Route target')}</small>}
        </span>
      </Readout>
    </div>
  }

  return <div className="raidMap" data-first={first || undefined} data-light={region === 'river' ? h.attempt % 2 ? 'dawn' : 'dusk' : region}>
    <CityScene district={region} attempt={h.attempt} />
    <Traces h={h} entries={choices} preview={preview} />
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

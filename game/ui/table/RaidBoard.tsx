import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { type WinCondition } from '../../outcomes.ts'
import { Fragment } from 'react'
import type { View } from '../../types.ts'
import { jobNames, leadsFor, raid, raidCount, type Heist, type Site } from '../../heist/model.ts'
import { pinnedOpening, safeExitCredits, type HeistView } from '../../heist/rules.ts'
import { choiceGains, pinOnly, poolFor } from '../../heist/kits.ts'
import { deadline, raceRaid, raidCorpGoal, raidGoal } from '../../heist/timing.ts'
import { CorpBrief } from '../heistOpposition.tsx'
import { corps, divisionFor, planFor } from '../../heist/plans.ts'
import { systems } from '../../heist/systems.ts'
import { shortPower, shortThreat, systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { LessonText } from './LessonText.tsx'
import { PrepTimer } from './PrepTimer.tsx'
import { bonusGoal, liveGoal, thinGrip, timeLeft, warehouseHint } from './raidGoals.ts'
import { ObjectiveRoute } from './ObjectiveRoute.tsx'
import { raidRoute } from './objectiveProgress.ts'
import { theftWarning } from '../../heist/reinforcement.ts'
import { responseFor } from '../../heist/response.ts'
import { prizeId, prizeLane, systemId } from '../../heist/physical.ts'
import { serverName } from '../../heist/contacts.ts'
import { missionName, bonusText, payloadText, Response } from '../heistContracts.tsx'
import { CardLink, HeistCard, gainHelp, lootSwap, title } from '../heistCards.tsx'
import { FinaleIntel, GridReport, iceReport } from '../heistIntel.tsx'
import { Readout } from './Readout.tsx'
import './raidBoard.css'

type Props = { h: Heist; view: View; jeitinho: boolean }

function LiveSystems({ view, compact }: { view: View; compact?: boolean }) {
  const art = useCardArt()
  const active = view.heist!.systems
  if (!active) return null
  return (['runner', 'corp'] as const).map(side => {
    const yours = side === 'runner'
    if (!active[side].length) return null
    const entries = active[side].map(id => {
      const { name, boon, threat } = systems[id]
      const probe = id === 'probe' && yours ? active.probe : undefined
      const text = (probe ? 'Patch · ' + title(probe.id) + (probe.installed ? '. ' : ' (offline). ') : '') + (yours ? boon : threat)
      const due = active.endCredits?.[id]
      const used = due === 0 || active.used.includes(id)
      const first = id === 'express' && yours && active.expressServer
      const repeat = id === 'afterimage' && yours && active.repeatTargets?.map(lane => serverName(lane)).join(' or ')
      const label = probe && !probe.installed ? 'Patch offline' : probe?.live && !used ? 'Payout on failed run' : due === 0 ? 'No payout this turn' : due ? 'Corp +' + due + '₡ if you end now'
        : used ? 'Used this turn' : first
        ? 'Breach a different server from ' + (view.servers.find(s => s.id === first)?.label ?? 'the first one')
        : repeat ? 'Breach ' + repeat + ' again for 2₡ and 2 extra accesses' : ''
      const preview = art(cards[systemId(id, yours ? 'hardware' : 'upgrade')].art)
      const badge = <><Glyph name={systemIcons[id]} />{name}</>
      if (compact) return <span key={id} data-used={used || undefined} data-preview={preview} data-action-note={label || undefined} aria-label={name + ' · ' + text + (label && ' ' + label)}>
        {badge}{used && <span aria-label={label}><Glyph name="check" /></span>}{(first || repeat) && <span data-first aria-label={label}>1/2</span>}
        {!!due && <span key={due} data-due aria-label={label}>+{due}₡</span>}
        <span className="raidSummary">{used || (probe && label) ? label : (yours ? shortPower : shortThreat)[id]}</span>
      </span>
      return <div className="raidEffect" data-side={side} key={id} data-preview={preview}>
        <Glyph name={systemIcons[id]} />
        <span><strong>{name}</strong>{label && <em>{label}</em>}<span>{text}</span></span>
      </div>
    })
    return compact
      ? <span className="raidChips" data-owner={side} key={side}>
          <b>{yours ? 'You' : 'Corp'}</b>{entries}
        </span>
      : <section className="raidSystems" data-owner={side} key={side}>
          <h3>{yours ? 'Stolen systems' : 'Corp systems'}</h3>{entries}
        </section>
  })
}

function ScoutClues({ h, report: { plan, ice } }: { h: Heist; report: Pick<HeistView, 'plan' | 'ice'> }) {
  const known = plan && planFor({ ...h, dossier: { plan, ice } })
  return <>
    {known && <Readout passive className="raidClue" label={'Finale plan · ' + known.title}
      help={'Scouted at HQ. ' + known.summary}><Glyph name="hq" />Plan · {known.title}</Readout>}
    {ice && <Readout passive className="raidClue" label={'Finale ice · ' + ice}
      help={iceReport(ice)}><Glyph name="rd" />Ice · {ice}</Readout>}
  </>
}

export function RaidResult({ site, heist, after, condition }: { site: Site; heist: Heist; after: Heist; condition?: WinCondition }) {
  const { payload } = heist
  const { result, loot, system, trial } = site
  const { name, boon, threat } = systems[system]
  const gains = pinnedOpening(heist) && !trial ? choiceGains(heist, after) : []
  return <>
    <h1 className="milestone">{result === 'stolen' ? site.audit ? 'Project secured' : name + ' stolen' : result === 'lost' ? 'Job lost' : 'Job complete'}</h1>
    <div className="raidReceipt" data-result={result}>
      {result === 'lost' && heist.job === 'relay' && condition === 'lockdown' && <span>Lockdown. Breach HQ and R&D in one turn before turn {deadline(heist)} ends.</span>}
      {result === 'lost' && raceRaid(heist) && condition === 'points' && <span>The Corp reached {raidCorpGoal} points.</span>}
      <div className="raidEffect">
        <Glyph name={systemIcons[system]} />
        <span>{result === 'stolen' ? (site.audit ? payloadText(payload) : boon) : result === 'off'
          ? <><b>+{safeExitCredits}₡ at Headquarters.</b> {name} is offline.</>
          : <><b>{result === 'scored' ? '+' + safeExitCredits + ' finale credits. The Corp scored ' : 'The Corp keeps '}{name}.</b> {threat}</>}</span>
      </div>
      {trial && <div className="raidOffer">
        <HeistCard preview id={loot} note="Site loot" />
        <HeistCard preview id={trial} note="Trial" />
      </div>}
      {!trial && result !== 'lost' && <HeistCard h={heist} preview id={loot} unlock={loot}
        note={leadsFor(after).includes(loot) ? 'Loot · New lead option' : pinnedOpening(heist) ? 'Loot · In deck' : 'Starts in hand · Inspect kit'} />}
      {!trial && result !== 'lost' && pinnedOpening(heist) && <span className="raidLootSwap">{lootSwap(heist, loot)}
        {leadsFor(after).length === 2 && <><br />Your lead and pin start in hand, even after a redraw.</>}
      </span>}
      {!!gains.length && <section className="raidGains">
        <div className="gainHeading">
          <small>{pinOnly(heist) ? 'Pin choices' : 'Sideboard'} · This heist</small>
          <Readout className="heistTipLink gainTotal" label={pinOnly(heist) ? 'Opening choices' : 'Sideboard choices'}
            help={pinOnly(heist)
              ? 'This counts your choices. One pin joins your lead in hand. The other three cards are drawn normally.'
              : 'This counts distinct cards available in Edit sideboard. Your deck still has six sideboard slots. Pin one of those cards to start in hand.'}>
            {poolFor(heist).length} → {poolFor(after).length}
          </Readout>
        </div>
        {gains.map(g => {
          const label = g.from === 'loot' ? 'From ' + title(g.kit) : g.from === 'alternates'
            ? 'After raid 1 · Alternate breakers' : 'After raid 1 · Spare breakers'
          return <div className="gainRow" data-source={g.from} key={g.from === 'loot' ? g.kit : g.from}>
            <Readout className="heistTipLink gainSource" label={label + ' · +' + g.cards.length} help={gainHelp(g)}>
              <b>+{g.cards.length}</b>{label}
            </Readout>
            <div className="gainNames">{g.cards.map((id, i) => <Fragment key={id}>
              {i > 0 && ' · '}<CardLink id={id} />
            </Fragment>)}</div>
          </div>
        })}
      </section>}
      <FinaleIntel h={after} />
    </div>
  </>
}

function Pressure({ view }: { view: View }) {
  const h = view.heist!
  if (deadline(h) !== undefined) return <PrepTimer view={view} />
  const turn = view.turn ? 'Turn ' + view.turn : 'Setup'
  return <span>{turn}{raceRaid(h) && <span className="raidCorpScore"> · Corp {view.corp.points}/{view.corp.goal}</span>}</span>
}

export function RaidTrack({ h, view, details, jeitinho }: Props & { details: () => void }) {
  const art = useCardArt()
  const { pushing, progress, ice, plan, systems: active } = view.heist!
  const site = raid(h)
  const route = raidRoute(view)
  const goal = route ? '' : liveGoal(view, jeitinho)
  const required = raidGoal(h.job)
  const guard = route && warehouseHint(view)
  const target = view.heist!.systemTarget
  const prize = target && site && systems[site.system].name
  const status = target && (target.status === 'stolen' ? 'Taken · finish the job'
    : target.status === 'scored' ? 'Corp scored' : target.status === 'removed' ? 'Upgrade gone' : target.status === 'unknown' ? 'Location unknown'
    : (target.lane === 'remote1' ? 'Steal' : 'Trash') + ' · ' + serverName(target.status === 'archives' ? 'archives' : target.lane))
  const grip = thinGrip(view)
  const watch = site && responseFor(h, view.heist!.scouted)
  const warning = watch && (watch.triggered ? 'Guard diverted to ' + serverName(watch.target)
    : watch.first ? 'Watching ' + serverName(watch.target) + ' · 1/2' : undefined)
  return <button className="objectiveTrack raidTrack" aria-haspopup="dialog" onClick={details}
    aria-description="Open heist details for rewards, system effects and scout reports">
    <span className="raidHead">
      <span className="raidLocation">
        {h.stage === 1 && h.corp ? <span className="raidFaction">{h.corp === 'hb' ? 'HB' : corps[h.corp].name}</span> :
          site && <span className="raidFaction">Raid {h.stage}/{raidCount(h)}</span>}
        <span className="raidSite">{site ? missionName(site) : jobNames[h.job]}</span>
      </span>
      <Pressure view={view} />
    </span>
    <span className="raidStatus" aria-live="polite">
      {route ? <ObjectiveRoute stops={route} progress={progress} /> : <strong key={goal}>{site && !view.winner && (pushing
        ? <Glyph name={systemIcons[site.system]} />
        : required === 2 && <span className="raidPips" aria-label={progress + ' of 2 complete'}>
            {[1, 2].map(n => <Glyph key={n} name={progress >= n ? 'diamond' : 'outlineDiamond'} />)}
          </span>)}{goal}</strong>}
      <Glyph name="info" />
    </span>
    {target && !view.winner && <span className="raidTargetLine" aria-live="polite"
      data-preview={site && !site.audit ? art(cards[prizeId(site)].art) : undefined}
      data-claimed={target.status === 'stolen' || undefined} data-scored={target.status === 'scored' || undefined}>
      {prize} · {status}{target.status === 'installed' && progress === required - 1 && h.job !== 'vault' ? ' before finishing' : ''}
    </span>}
    {(grip || guard || (site && (plan || ice || view.heist!.project || warning)) || !!active?.runner.length || !!active?.corp.length) &&
      <span className="raidSignals" aria-live="polite">
        {grip && <span className="raidClue gripWarning" title={grip.tip}>{grip.label}</span>}
        {guard && <span className="raidClue">{guard}</span>}
        {warning && <span className="raidClue">{warning}</span>}
        {site?.audit && <span className="raidClue">Project · {projectLocation(view.heist!)}</span>}
        {site && <ScoutClues h={h} report={view.heist!} />}
        <LiveSystems view={view} compact />
      </span>}
  </button>
}

function projectLocation(raid: HeistView) {
  const loc = raid.project
  if (loc === 'remote1') {
    const n = raid.projectAdvancement
    return 'Server 1' + (n ? ' · ' + n + (n === 1 ? ' advancement' : ' advancements') : '')
  }
  return loc === 'archives' ? 'Archives' : loc === 'stolen' ? 'Stolen' :
    loc === 'scored' ? 'Corp scored' : 'Unknown'
}

export function RaidBriefing({ h, view, jeitinho, objective }: Props & {
  objective: string
}) {
  const site = raid(h), system = site && systems[site.system]
  const { pushing, progress } = view.heist!
  const due = deadline(view.heist!)
  const guard = site && theftWarning(h, site, view.heist!.scouts)
  const grip = thinGrip(view)
  return <>
    <div className="raidHead"><span>{site ? missionName(site) : jobNames[h.job]} · {h.stage}/{raidCount(h) + 1}</span>
      <Pressure view={view} />
    </div>
    {h.job !== 'hq' && h.corp && <CorpBrief id={divisionFor(h)} faction={h.corp} />}
    {grip && <p className="gripWarning">{grip.tip}</p>}
    <h2 className="heistGoal"><LessonText>{view.winner ? view.reason ?? 'Job over'
      : pushing ? bonusGoal(view) : objective}</LessonText></h2>
    {site && system && !view.winner && <>
      {raceRaid(h) && <p>The Corp wins this raid at {view.corp.goal} points. Finishing your objective ends the raid.</p>}
      {due !== undefined && <p>Lockdown at the end of Runner turn {due}. {timeLeft(view, due)}.</p>}
      {!pushing && progress > 0 && progress < raidGoal(h.job) && <p><b>{liveGoal(view, jeitinho)}.</b></p>}
      {h.job === 'vault' && <p>Servers 2 and 3 start with a facedown card each. One is an agenda.</p>}
      {h.job === 'exchange' && <p>Use either server or both. Extra accesses and repeat accesses to the same card count.</p>}
      {site.audit ? <p>Project · {projectLocation(view.heist!)}. {view.heist!.project === 'scored'
        ? 'Finish the central breaches for loot and credits.'
        : (view.heist!.projectAdvancement ?? 0) >= 2
          ? 'The project can be scored next turn.'
          : 'Only the original copy from Server 1 counts.'}</p>
        : site.job === 'evidence' && !progress && <p>Server 1 starts with an agenda.</p>}
      {guard && <p>On theft · {guard}</p>}
      <Response h={h} scouted={view.heist!.scouted} />
      <div className="raidPrize">
        <CardLink id={site.loot} note="Loot" />
        {site.audit ? <p>Steal the project before completing both central breaches to sell or publish it. {payloadText(undefined)}. Publishing recruits the Journalist.</p> : <>
          <CardLink id={prizeId(site)} note={serverName(prizeLane(site))} />
          <p>{view.heist!.systemTarget?.status === 'stolen' ? 'System taken. Finish the job to keep it.'
            : view.heist!.systemTarget?.status === 'scored' ? 'Corp scored the system. Finish the job for loot and credits.'
            : view.heist!.systemTarget?.status === 'removed' ? 'The upgrade left play. Finish the job for loot and credits.'
            : view.heist!.systemTarget?.status === 'archives' ? 'The agenda is in Archives.'
            : view.heist!.systemTarget?.status === 'unknown' ? 'The system moved to a hidden zone.'
            : bonusText(site)} {system.boon}</p>
        </>}
        <p>Finish without the system for {safeExitCredits} finale credits. If the Corp scores it or you lose this raid, its upgrade starts in the finale. {system.threat}</p>
      </div>
      <p>Flatlining or conceding ends the whole heist.</p>
    </>}
    {h.job === 'hq' && due !== undefined && !view.winner && <p>Lockdown after Runner turn {due}. {timeLeft(view, due)}. Reach 7 points before then.</p>}
    {!site && jeitinho && <p>
      <b>Jeitinho · {view.runner.scored.filter(c => c.id === 'jeitinho').length}/3 scored.</b>{' '}
      Make successful runs on HQ, R&amp;D and Archives in one turn. Score an installed copy at turn end, even if you installed it after the runs. Each is worth 0 points. Three copies win.
      {view.active === 'runner' && view.heist!.centralRuns && <>{' '}Successful centrals this turn · {view.servers
        .filter(s => view.heist!.centralRuns!.includes(s.id)).map(s => s.label).join(', ') || 'none'}.</>}
    </p>}
    <GridReport h={h} />
    <LiveSystems view={view} />
  </>
}

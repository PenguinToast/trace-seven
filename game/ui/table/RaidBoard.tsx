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
import { divisionFor, planFor } from '../../heist/plans.ts'
import { systems } from '../../heist/systems.ts'
import { shortPower, shortThreat, systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { LessonText } from './LessonText.tsx'
import { PrepTimer } from './PrepTimer.tsx'
import { bonusGoal, liveGoal, thinGrip, timeLeft, warehouseHint } from './raidGoals.ts'
import { ObjectiveRoute } from './ObjectiveRoute.tsx'
import { raidRoute } from './objectiveProgress.ts'
import { canDraft } from '../../heist/drafts.ts'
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
  const added = gains.reduce((n, gain) => n + gain.cards.length, 0)
  const won = result !== 'lost'
  const addedLoot = won && !trial && pinnedOpening(heist)
  return <>
    <h1 className="milestone">{won ? 'Raid complete' : 'Raid lost'}</h1>
    <div className="raidReceipt" data-result={result}>
      {!won && <span className="raidOutcome">
        {condition === 'lockdown' ? 'Lockdown on turn ' + deadline(heist) + '. ' :
          raceRaid(heist) && condition === 'points' && 'The Corp reached ' + raidCorpGoal + ' points. '}
        <strong>The heist continues.</strong> No loot. Intel carries over.
      </span>}
      {trial && won && <>
        <strong>Next, choose one card.</strong>
        <div className="raidOffer">
          <HeistCard preview id={loot} note="Site loot" />
          <HeistCard preview id={trial} note="Trial · This heist" />
        </div>
      </>}
      {!trial && won && <HeistCard h={heist} preview id={loot} unlock={loot}
        note={leadsFor(after).includes(loot) ? 'In deck · Lead option' : addedLoot ? 'Added to your deck' : 'Starts in hand · Inspect kit'} />}
      <div className="raidEffect">
        <Glyph name={systemIcons[system]} />
        <span>{result === 'stolen' ? site.audit ? payloadText(payload) : <>
          <b>{name} starts installed {after.job === 'hq' ? 'in the finale' : 'in every remaining game'}.</b> {boon}
        </> : result === 'off'
          ? <><b>+{safeExitCredits}₡ in the finale.</b> {name} is offline.</>
          : <>{result === 'scored' && <b>+{safeExitCredits}₡ in the finale. </b>}<b>The Corp gets {name} in the finale.</b> {threat}</>}</span>
      </div>
      {(addedLoot || added > 0) && <details className="raidChanges">
        <summary><Glyph name="chevron" />{addedLoot ? 'Deck changes' : 'Opening hand'}
          {added > 0 && <span>+{added} {pinOnly(heist) ? 'support' : 'sideboard'} {added === 1 ? 'choice' : 'choices'}</span>}
        </summary>
        {addedLoot && <p className="raidLootSwap">{lootSwap(heist, loot)}
          {leadsFor(after).length === 2 && <> Redraw keeps your lead and support.</>}
        </p>}
        {!!gains.length && <section className="raidGains">
          <div className="gainHeading">
            <small>{pinOnly(heist) ? 'Support cards' : 'Sideboard'} · This heist</small>
            <Readout className="heistTipLink gainTotal" label={pinOnly(heist) ? 'Opening choices' : 'Sideboard choices'}
              help={pinOnly(heist)
                ? 'Start with your lead, one support and three random cards.'
                : 'Six sideboard slots. One card starts in hand as your support.'}>
              {poolFor(heist).length} → {poolFor(after).length}
            </Readout>
          </div>
          {gains.map(g => {
            const label = g.from === 'loot' ? 'From ' + title(g.kit) : g.from === 'alternates'
              ? 'Alternate breakers' : 'Spare breakers'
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
      </details>}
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
  const optional = target && (target.status === 'installed' || target.status === 'archives')
  const status = target && (target.status === 'stolen' ? 'Taken · Keep on a win'
    : target.status === 'scored' ? 'Corp scored' : target.status === 'removed' ? 'Upgrade gone' : 'Location unknown')
  const grip = thinGrip(view)
  const watch = site && responseFor(h, view.heist!.scouted)
  const warning = watch && (watch.triggered ? 'Guard diverted to ' + serverName(watch.target)
    : watch.first ? 'Watching ' + serverName(watch.target) + ' · 1/2' : undefined)
  return <button className="objectiveTrack raidTrack" aria-haspopup="dialog" onClick={details}
    aria-description="Open heist details for rewards, system effects and scout reports">
    <span className="raidHead">
      <span className="raidLocation">
        {site && <span className="raidNumber">Raid {h.stage}/{raidCount(h)}</span>}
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
      {optional ? <>Optional · {target.lane === 'remote1' ? 'Steal' : 'Trash'} {prize} in {serverName(target.status === 'archives' ? 'archives' : target.lane)}
        {progress === required - 1 && h.job !== 'vault' && h.job !== 'evidence' && (h.job === 'warehouse' ? ' before HQ' : ' before finishing')}</> :
        <>{prize} · {status}</>}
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
  const state = view.heist!.systemTarget?.status ?? view.heist!.project
  const taken = state === 'stolen'
  const missed = state === 'scored' || state === 'removed'
  const underway = site && progress > 0 && progress < raidGoal(h.job)
  const atRisk = site && !taken && !missed && prizeLane(site) === 'remote1'
  const targetName = site?.audit ? 'project' : 'agenda'
  return <>
    <div className="raidHead"><span>{site ? 'Raid ' + h.stage + '/' + raidCount(h) + ' · ' + missionName(site) : 'Finale · ' + jobNames[h.job]}</span>
      <Pressure view={view} />
    </div>
    {grip && <p className="gripWarning">{grip.tip}</p>}
    <h2 className="heistGoal"><LessonText>{view.winner ? view.reason ?? 'Job over'
      : pushing ? bonusGoal(view) : underway ? liveGoal(view, jeitinho) : objective}</LessonText></h2>
    {site && system && !view.winner && <>
      {raceRaid(h) && <p>{due === undefined && 'No turn limit. '}The Corp wins at {view.corp.goal} points.</p>}
      {due !== undefined && <p>Lockdown after Runner turn {due}. {timeLeft(view, due)}.</p>}
      {h.job === 'warehouse' && !progress && <p>Empty Archives still counts.</p>}
      {h.job === 'vault' && <p>One of the facedown cards in Servers 2 and 3 is an agenda.</p>}
      {h.job === 'exchange' && <p>Extra and repeat accesses count.</p>}
      {site.audit ? <p>Project · {projectLocation(view.heist!)}. {!missed && !taken && ((view.heist!.projectAdvancement ?? 0) >= 2
          ? 'The Corp can score it next turn.' : 'Only the original agenda counts.')}</p>
        : site.job === 'evidence' && !progress && <p>Server 1 starts with an agenda.</p>}
      {guard && <p>On theft · {guard}</p>}
      <Response h={h} scouted={view.heist!.scouted} />
      <div className="raidPrize">
        <div className="raidReward">
          <CardLink id={site.loot} note="Win" />
          <span>{canDraft(h) ? 'Site loot or a trial.' : 'In your deck for this heist.'}</span>
        </div>
        {site.audit ? !missed && <p><b>{taken ? 'Project payout.' : 'Optional · ' + bonusText(site)}</b> {payloadText(undefined)}. Publishing recruits the Journalist.</p> : <>
          <CardLink id={prizeId(site)} note={taken ? 'Taken' : missed ? 'Unavailable' : 'Optional'} />
          {!missed && <p>{taken ? 'Win to keep it.' : state === 'archives' ? 'Steal from Archives before finishing.' :
            state === 'unknown' ? 'Location unknown.' : bonusText(site)}{' '}
            <b>Starts installed in remaining games.</b> {system.boon}</p>}
        </>}
        {!taken && <p><b>+{safeExitCredits}₡ in the finale</b> if you win without it.</p>}
      </div>
      <p className="raidRisk">The Corp gets {system.name} in the finale
        {state === 'scored' ? ' (scored)' : ' if it wins this raid' + (atRisk ? ' or scores the ' + targetName : '')}. {system.threat}</p>
      <p>A flatline or concession ends the heist.</p>
    </>}
    {h.job !== 'hq' && h.corp && <CorpBrief id={divisionFor(h)} faction={h.corp} />}
    {h.job === 'hq' && due !== undefined && !view.winner && <p>Lockdown after Runner turn {due}. {timeLeft(view, due)}.</p>}
    {!site && jeitinho && <p>
      <b>Jeitinho · {view.runner.scored.filter(c => c.id === 'jeitinho').length}/3 scored.</b>{' '}
      Successful runs on all three centrals in one turn let you score an installed copy at turn end. Three copies win.
      {view.active === 'runner' && view.heist!.centralRuns && <>{' '}Successful centrals this turn · {view.servers
        .filter(s => view.heist!.centralRuns!.includes(s.id)).map(s => s.label).join(', ') || 'none'}.</>}
    </p>}
    <GridReport h={h} />
    <LiveSystems view={view} />
  </>
}

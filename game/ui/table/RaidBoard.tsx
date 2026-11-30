import type { View } from '../../types.ts'
import { jobNames, raid, automaticTheft, type Heist, type Site } from '../../heist/model.ts'
import { safeExitCredits, type HeistView } from '../../heist/rules.ts'
import { deadline, raceRaid, raidCorpGoal } from '../../heist/timing.ts'
import { corpPlans, corps } from '../../heist/plans.ts'
import { systems } from '../../heist/systems.ts'
import { shortPower, shortThreat, systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { LessonText } from './LessonText.tsx'
import { PrepTimer } from './PrepTimer.tsx'
import { bonusGoal, liveGoal, thinGrip, timeLeft } from './raidGoals.ts'
import { theftWarning } from '../../heist/reinforcement.ts'
import { responseFor } from '../../heist/response.ts'
import { serverName } from '../../heist/contacts.ts'
import { missionName, bonusText, payloadText, Response } from '../heistContracts.tsx'
import { CardLink, HeistCard, title } from '../heistCards.tsx'
import './raidBoard.css'

type Props = { h: Heist; view: View; jeitinho: boolean }

function LiveSystems({ view, compact }: { view: View; compact?: boolean }) {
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
      const label = probe && !probe.installed ? 'Patch offline' : probe?.live && !used ? 'Payout on failed run' : due === 0 ? 'No payout this turn' : due ? 'Corp +' + due + '₡ if you end now'
        : used ? 'Used this turn' : first
        ? 'Breach a different server from ' + (view.servers.find(s => s.id === first)?.label ?? 'the first one')
        : ''
      const tooltip = (yours ? 'Stolen · ' : 'Corp · ') + name + '. ' + text + (label && ' ' + label)
      const badge = <><Glyph name={systemIcons[id]} />{name}</>
      if (compact) return <span key={id} data-used={used || undefined} title={tooltip}>
        {badge}{used && <span aria-label={label}><Glyph name="check" /></span>}{first && <span data-first aria-label={label}>1/2</span>}
        {!!due && <span key={due} data-due aria-label={label}>+{due}₡</span>}
        <span className="raidSummary">{used || (probe && label) ? label : (yours ? shortPower : shortThreat)[id]}</span>
      </span>
      return <div className="raidEffect" data-side={side} key={id}>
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

export function ScoutClues({ report: { plan, ice } }: { report: Pick<HeistView, 'plan' | 'ice'> }) {
  return <>
    {plan && <span className="raidClue" title="Scouted at HQ · Corp plan"><Glyph name="hq" />{corpPlans[plan].title}</span>}
    {ice && <span className="raidClue" title="Scouted at R&D · Main ice"><Glyph name="rd" />{ice}</span>}
  </>
}

export function RaidResult({ site, heist, reason }: { site: Site; heist: Heist; reason?: string }) {
  const { dossier: intel, payload } = heist
  const { result, loot, system } = site
  const { name, boon, threat } = systems[system]
  return <>
    <h1 className="milestone">{result === 'stolen' ? site.audit ? 'Project secured' : name + ' stolen' : result === 'off' ? 'Safe exit' : 'Job lost'}</h1>
    <div className="raidReceipt" data-result={result}>
      {result === 'lost' && raceRaid(heist) && reason === 'Lockdown' && <span>The push expired. Get your breaker and credits ready before finishing the objective.</span>}
      {result === 'lost' && raceRaid(heist) && reason === 'Agenda points' && <span>The Corp reached {raidCorpGoal} points. Check advanced remotes to buy time.</span>}
      <div className="raidEffect">
        <Glyph name={systemIcons[system]} />
        <span>{result === 'stolen' ? (site.audit ? payloadText(payload) : boon) : result === 'off'
          ? <><b>+{safeExitCredits}₡ at Headquarters.</b> {name} is offline.</>
          : <><b>The Corp keeps {name}.</b> {threat}</>}</span>
      </div>
      {result !== 'lost' && <HeistCard preview id={loot} unlock={loot} note="Starts in hand · Inspect kit" />}
      {(intel?.plan || intel?.ice) && <div className="raidSignals">Intel kept <ScoutClues report={intel} /></div>}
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
  const { pushing, progress, ice, plan, systems: active } = view.heist!
  const site = raid(h)
  const goal = liveGoal(view, jeitinho)
  const grip = thinGrip(view)
  const watch = site && responseFor(h, view.heist!.scouted)
  const warning = watch && (watch.triggered ? 'Guard diverted to ' + serverName(watch.target)
    : h.stage === 2 && watch.first ? 'Watching ' + serverName(watch.target) : undefined)
  return <button className="objectiveTrack raidTrack" aria-haspopup="dialog" onClick={details}
    aria-description="Open heist details for rewards, system effects and scout reports">
    <span className="raidHead">
      <span className="raidLocation">
        {h.stage === 1 && h.corp && <span className="raidFaction">{h.corp === 'hb' ? 'HB' : corps[h.corp].name}</span>}
        <span className="raidSite">{site ? missionName(site) : jobNames[h.job]}</span>
      </span>
      <Pressure view={view} />
    </span>
    <span className="raidStatus" aria-live="polite">
      <strong key={goal}>{site && !view.winner && (pushing
        ? <Glyph name={systemIcons[site.system]} />
        : <span className="raidPips" aria-label={progress + ' of 2 complete'}>
            {[1, 2].map(n => <Glyph key={n} name={progress >= n ? 'diamond' : 'outlineDiamond'} />)}
          </span>)}{goal}</strong>
      <Glyph name="info" />
    </span>
    {(grip || (site && (plan || ice || view.heist!.project || warning)) || !!active?.runner.length || !!active?.corp.length) &&
      <span className="raidSignals" aria-live="polite">
        {grip && <span className="raidClue gripWarning" title={grip.tip}>{grip.label} · Draw</span>}
        {warning && <span className="raidClue">{warning}</span>}
        {site?.audit && <span className="raidClue">Project · {projectLocation(view.heist!)}</span>}
        {site && <ScoutClues report={view.heist!} />}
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

export function RaidBriefing({ h, view, jeitinho, objective, tip }: Props & {
  objective: string; tip?: string
}) {
  const site = raid(h), system = site && systems[site.system]
  const { pushing, progress } = view.heist!
  const due = deadline(view.heist!)
  const training = automaticTheft(h)
  const guard = site && theftWarning(h, site, view.heist!.scouts)
  const grip = thinGrip(view)
  return <>
    <div className="raidHead"><span>{site ? missionName(site) : jobNames[h.job]} · {h.stage}/3</span>
      <Pressure view={view} />
    </div>
    {h.stage === 1 && h.corp && <p><b>{corps[h.corp].name}</b> · {corps[h.corp].summary}</p>}
    {grip && <p className="gripWarning">{grip.tip}</p>}
    <h2 className="heistGoal"><LessonText>{view.winner ? view.reason ?? 'Job over'
      : pushing ? bonusGoal(view) : objective}</LessonText></h2>
    {site && system && !view.winner && <>
      {raceRaid(h) && <p>The Corp wins this raid at {view.corp.goal} points.{!pushing && ' Push for the bonus and you have until the end of your next turn.'}</p>}
      {due !== undefined && <p>Lockdown at the end of Runner turn {due}. {timeLeft(view, due)}.</p>}
      {!pushing && progress === 1 && <p><b>{liveGoal(view, jeitinho)}.</b></p>}
      {site.audit ? <p>Project · {projectLocation(view.heist!)}. {view.heist!.project === 'scored'
        ? 'Finish the central breaches for the safe exit.'
        : (view.heist!.projectAdvancement ?? 0) >= 2
          ? 'The Corp may score next turn. Take the project now or focus on the safe exit.'
          : 'Only the original copy from Server 1 counts.'}</p>
        : site.job === 'evidence' && !progress && <p>Server 1 starts with an agenda.</p>}
      {guard && <p>On theft · {guard}</p>}
      <Response h={h} scouted={view.heist!.scouted} />
      {!pushing && tip && <p>{tip}</p>}
      <div className="raidPrize">
        <CardLink id={site.loot} note="Loot" />
        {site.audit ? <p>Breach both centrals for the card and {safeExitCredits}₡ at Headquarters. Also steal the project to choose a payout. {payloadText(undefined)}. Publishing recruits the Journalist.</p> : <p>{training ? 'Finish this raid to take the card and steal ' + system.name + '.'
          : pushing ? 'You committed to stealing ' + system.name + '.'
          : 'Leave with the card and ' + safeExitCredits + ' finale credits to disable ' + system.name + '. ' +
            bonusText(site) + ' Earn the card and system instead.'}</p>}
        {!site.audit && <p><b>Stolen</b> · {system.boon}</p>}
        <p><b data-owner="corp">Miss</b> · Lose this raid’s rewards. The Corp keeps {system.name}. {system.threat}</p>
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
    <LiveSystems view={view} />
  </>
}

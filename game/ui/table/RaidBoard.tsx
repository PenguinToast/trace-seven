import { cardLabel } from '../cards/names.ts'
import { display } from '../i18n/slots.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { type WinCondition } from '../../outcomes.ts'
import { Fragment } from 'react'
import type { View } from '../../types.ts'
import { leadsFor, raidCount, type Heist, type Site } from '../../heist/model.ts'
import { pinnedOpening, safeExitCredits, type HeistView } from '../../heist/rules.ts'
import { choiceGains, pinOnly, poolFor } from '../../heist/kits.ts'
import { deadline, raceRaid, raidCorpGoal, raidGoal } from '../../heist/timing.ts'
import { CorpBrief } from '../heistOpposition.tsx'
import { divisionFor, planFor } from '../../heist/plans.ts'
import { systems } from '../../heist/systems.ts'
import { shortPower, shortThreat, systemIcons } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { displayKeywords } from './keywordText.tsx'
import { LessonContent, LessonText } from './LessonText.tsx'
import { PrepTimer } from './PrepTimer.tsx'
import { bonusGoal, liveGoal, raidServer, thinGrip, timeLeft, warehouseHint } from './raidGoals.ts'
import { ObjectiveRoute } from './ObjectiveRoute.tsx'
import { raidRoute } from './objectiveProgress.ts'
import { canDraft } from '../../heist/drafts.ts'
import { theftWarning } from '../../heist/reinforcement.ts'
import { responseFor } from '../../heist/response.ts'
import { prizeId, prizeLane, systemId } from '../../heist/physical.ts'
import { currentMission, missionGoal, bonusText, payloadText, Response } from '../heistContracts.tsx'
import { CardLink, HeistCard, gainHelp, lootSwap, useHeistText } from '../heistCards.tsx'
import { FinaleIntel, GridReport, iceReport } from '../heistIntel.tsx'
import { Readout } from './Readout.tsx'
import './raidBoard.css'

type Props = { h: Heist; view: View; jeitinho: boolean }

function LiveSystems({ view, compact }: { view: View; compact?: boolean }) {
  const { t, kitName } = useHeistText()
  const art = useCardArt()
  const active = view.heist!.systems
  if (!active) return null
  return (['runner', 'corp'] as const).map(side => {
    const yours = side === 'runner'
    if (!active[side].length) return null
    const entries = active[side].map(id => {
      const { name, boon, threat } = systems[id]
      const probe = id === 'probe' && yours ? active.probe : undefined
      const text = (probe ? t('Patch') + ' · ' + kitName(probe.id) + (probe.installed ? '. ' : ' (' + t('offline') + '). ') : '') + t(catalogKey(yours ? boon : threat))
      const due = active.endCredits?.[id]
      const used = due === 0 || active.used.includes(id)
      const first = id === 'express' && yours && active.expressServer
      const repeat = id === 'afterimage' && yours && active.repeatTargets?.map(lane => raidServer(lane, t)).join(' ' + t('or') + ' ')
      const label = probe && !probe.installed ? t('Patch offline') : probe?.live && !used ? t('Payout on failed run') : due === 0 ? t('No payout this turn') : due ? t('Corp +{n}₡ if you end now', { n: due })
        : used ? t('Used this turn') : first
        ? t('Breach a different server from {server}', { server: t(catalogKey(view.servers.find(s => s.id === first)?.label ?? 'the first one')) })
        : repeat ? t('Breach {server} again for 2₡ and 2 extra accesses', { server: display(repeat) }) : ''
      const preview = art(cards[systemId(id, yours ? 'hardware' : 'upgrade')].art)
      const badge = <><Glyph name={systemIcons[id]} />{t(name)}</>
      if (compact) return <span key={id} data-used={used || undefined} data-preview={preview} data-action-note={label || undefined} aria-label={t(name) + ' · ' + text + (label && ' ' + label)}>
        {badge}{used && <span aria-label={label}><Glyph name="check" /></span>}{(first || repeat) && <span data-first aria-label={label}>1/2</span>}
        {!!due && <span key={due} data-due aria-label={label}>+{due}₡</span>}
        <span className="raidSummary">{used || (probe && label) ? label : t(catalogKey((yours ? shortPower : shortThreat)[id]))}</span>
      </span>
      return <div className="raidEffect" data-side={side} key={id} data-preview={preview}>
        <Glyph name={systemIcons[id]} />
        <span><strong>{t(name)}</strong>{label && <em>{label}</em>}<span>{text}</span></span>
      </div>
    })
    return compact
      ? <span className="raidChips" data-owner={side} key={side}>
          <b>{t(yours ? 'You' : 'Corp')}</b>{entries}
        </span>
      : <section className="raidSystems" data-owner={side} key={side}>
          <h3>{t(yours ? 'Stolen systems' : 'Corp systems')}</h3>{entries}
        </section>
  })
}

function ScoutClues({ h, report: { plan, ice } }: { h: Heist; report: Pick<HeistView, 'plan' | 'ice'> }) {
  const { t, names } = useLanguage()
  const known = plan && planFor({ ...h, dossier: { plan, ice } }, { t, names })
  return <>
    {known && <Readout passive className="raidClue" label={t('Finale plan') + ' · ' + t(known.title)}
      help={t('Scouted at HQ.') + ' ' + known.summary}><Glyph name="hq" />{t('Plan ·')} {t(known.title)}</Readout>}
    {ice && <Readout passive className="raidClue" label={t('Finale ice') + ' · ' + t(ice)}
      help={iceReport(ice, t)}><Glyph name="rd" />{t('Ice ·')} {t(ice)}</Readout>}
  </>
}

export function RaidResult({ site, heist, after, condition }: { site: Site; heist: Heist; after: Heist; condition?: WinCondition }) {
  const language = useHeistText()
  const { t, kitName } = language
  const { payload } = heist
  const { result, loot, system, trial } = site
  const { name, boon, threat } = systems[system]
  const gains = pinnedOpening(heist) && !trial ? choiceGains(heist, after) : []
  const added = gains.reduce((n, gain) => n + gain.cards.length, 0)
  const due = deadline(heist)
  const won = result !== 'lost'
  const addedLoot = won && !trial && pinnedOpening(heist)
  return <>
    <div className="raidReceipt" data-result={result}>
      {won && (condition === 'jobComplete' || condition === 'bonusSecured') && <span className="raidOutcome">
        <strong>{t('Objective met')}</strong> · {t(catalogKey(missionGoal(site)))}
      </span>}
      {!won && <span className="raidOutcome">
        {condition === 'lockdown' && due !== undefined ? t('Lockdown on turn {n}.', { n: due }) + ' ' :
          raceRaid(heist) && condition === 'points' && t('The Corp reached {n} points.', { n: raidCorpGoal }) + ' '}
        <strong>{t('The heist continues.')}</strong> {t('No loot. Intel carries over.')}
      </span>}
      {trial && won && <>
        <strong>{t('Next, choose one card.')}</strong>
        <div className="raidOffer">
          <HeistCard preview id={loot} note={t('Site loot')} />
          <HeistCard preview id={trial} note={t('Trial · This heist')} />
        </div>
      </>}
      {!trial && won && <HeistCard h={heist} preview id={loot} unlock={loot}
        note={t(leadsFor(after).includes(loot) ? 'In deck · Lead option' : addedLoot ? 'Added to your deck' : 'Starts in hand · Inspect kit')} />}
      <div className="raidEffect">
        <Glyph name={systemIcons[system]} />
        <span>{result === 'stolen' ? site.audit ? payloadText(payload, t) : <>
          <b>{t(name)} {t('starts installed')} {t(after.job === 'hq' ? 'in the finale' : 'in every remaining game')}.</b> {t(catalogKey(boon))}
        </> : result === 'off'
          ? <><b>+{safeExitCredits}{t('₡ in the finale.')}</b> {t(name)} {t('is offline.')}</>
          : <>{result === 'scored' && <b>+{safeExitCredits}{t('₡ in the finale.')} </b>}<b>{t('The Corp gets')} {t(name)} {t('in the finale.')}</b> {t(threat)}</>}</span>
      </div>
      {(addedLoot || added > 0) && <details className="raidChanges">
        <summary><Glyph name="chevron" />{t(addedLoot ? 'Deck changes' : 'Opening hand')}
          {added > 0 && <span>+{added} {t(added === 1 ? 'choice' : 'choices')}</span>}
        </summary>
        {addedLoot && <p className="raidLootSwap">{lootSwap(heist, loot, language)}
          {leadsFor(after).length === 2 && <> {t('Redraw keeps your lead and support.')}</>}
        </p>}
        {!!gains.length && <section className="raidGains">
          <div className="gainHeading">
            <small>{t(pinOnly(heist) ? 'Support cards' : 'Available cards')} {t('· This heist')}</small>
            <Readout className="heistTipLink gainTotal" label={t(pinOnly(heist) ? 'Opening choices' : 'Available cards')}
              help={t(pinOnly(heist)
                ? 'Start with your lead, one support and three random cards.'
                : 'Your lead is your signature or loot. Support is one of six deck slots you can edit from heist 2.')}>
              {poolFor(heist).length} → {poolFor(after).length}
            </Readout>
          </div>
          {gains.map(g => {
            const label = g.from === 'loot' ? t('From {card}', { card: kitName(g.kit) }) : t(g.from === 'alternates'
              ? 'Alternate breakers' : 'Spare breakers')
            return <div className="gainRow" data-source={g.from} key={g.from === 'loot' ? g.kit : g.from}>
              <Readout className="heistTipLink gainSource" label={label + ' · +' + g.cards.length} help={gainHelp(g, language)}>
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
  const { t } = useLanguage()
  const h = view.heist!
  if (deadline(h) !== undefined) return <PrepTimer view={view} />
  const turn = view.turn ? t('Turn') + ' ' + view.turn : t('Setup')
  return <span>{turn}{raceRaid(h) && <span className="raidCorpScore"> {t('· Corp')} {view.corp.points}/{view.corp.goal}</span>}</span>
}

export function RaidTrack({ h, view, details, jeitinho }: Props & { details: () => void }) {
  const language = useLanguage()
  const { t, names } = language
  // A tap on the tracker opens the briefing. Hover or hold to define a term.
  const clue = (text: string) => displayKeywords(text, undefined, language, undefined, true)
  const art = useCardArt()
  const { pushing, progress, ice, plan, systems: active } = view.heist!
  const { site, name } = currentMission(h)
  const route = raidRoute(view)
  const goal = route ? '' : liveGoal(view, jeitinho, language)
  const required = raidGoal(h.job)
  const guard = route && warehouseHint(view, t)
  const target = view.heist!.systemTarget
  const prize = target && language.title(target)
  const optional = target && (target.status === 'installed' || target.status === 'archives')
  const status = target && (target.status === 'stolen' ? 'Taken · Keep on a win'
    : target.status === 'scored' ? 'Corp scored' : target.status === 'removed' ? 'Upgrade gone' : 'Location unknown')
  const grip = thinGrip(view, t)
  const watch = site && responseFor(h, view.heist!.scouted)
  const warning = watch && (watch.triggered ? t('Ice diverted to {server}', { server: raidServer(watch.target, t) })
    : watch.first ? t('Watching {server}', { server: raidServer(watch.target, t) }) + ' · 1/2' : undefined)
  return <button className="objectiveTrack raidTrack" aria-haspopup="dialog" onClick={details}
    aria-description={t('Open heist details for rewards, system effects and scout reports')}>
    <span className="raidHead">
      <span className="raidLocation">
        {site && <span className="raidNumber">{t('Raid')} {h.stage}/{raidCount(h)}</span>}
        <span className="raidSite">{t(catalogKey(name))}</span>
      </span>
      <Pressure view={view} />
    </span>
    <span className="raidStatus" aria-live="polite">
      {route ? <ObjectiveRoute stops={route} progress={progress} /> : <strong key={goal}>{site && !view.winner && (pushing
        ? <Glyph name={systemIcons[site.system]} />
        : required === 2 && <span className="raidPips" aria-label={t('{n} of 2 complete', { n: progress })}>
            {[1, 2].map(n => <Glyph key={n} name={progress >= n ? 'diamond' : 'outlineDiamond'} />)}
          </span>)}{clue(goal)}</strong>}
      <Glyph name="info" />
    </span>
    <GridReport h={h} compact />
    {target && prize && !view.winner && <span className="raidTargetLine" aria-live="polite"
      data-preview={site && !site.audit ? art(cards[prizeId(site)].art) : undefined}
      data-claimed={target.status === 'stolen' || undefined} data-scored={target.status === 'scored' || undefined}>
      {optional ? <>{t('Optional ·')} {t(target.lane === 'remote1' ? 'Steal {card} in {server}' : 'Trash {card} in {server}', { card: prize, server: raidServer(target.status === 'archives' ? 'archives' : target.lane, t) })}
        {progress === required - 1 && h.job !== 'vault' && h.job !== 'evidence' && ' ' + t(h.job === 'warehouse' ? 'before HQ' : 'before finishing')}</> :
        <>{cardLabel(prize)} · {status && t(status)}</>}
    </span>}
    {(grip || guard || (site && (plan || ice || view.heist!.project || warning)) || !!active?.runner.length || !!active?.corp.length) &&
      <span className="raidSignals" aria-live="polite">
        {grip && <span className="raidClue gripWarning" title={t(catalogKey(grip.tip))}>{grip.label}</span>}
        {guard && <span className="raidClue">{names(guard)}</span>}
        {warning && <span className="raidClue">{clue(warning)}</span>}
        {site?.audit && <span className="raidClue">{clue(projectLocation(view.heist!, t))}</span>}
        {site && <ScoutClues h={h} report={view.heist!} />}
        <LiveSystems view={view} compact />
      </span>}
  </button>
}

function projectLocation(raid: HeistView, t: Translate) {
  const loc = raid.project
  const n = loc === 'remote1' && raid.projectAdvancement
  const where = loc === 'remote1' || loc === 'archives' ? raidServer(loc, t)
    : t(loc === 'stolen' ? 'Stolen' : loc === 'scored' ? 'Corp scored' : 'Unknown')
  return t('Agenda ·') + ' ' + where + (n ? ' · ' + t(n === 1 ? '{n} advancement counter' : '{n} advancement counters', { n }) : '')
}

export function RaidBriefing({ h, view, jeitinho }: Props) {
  const language = useHeistText()
  const { t, cardName } = language
  const { site, name, goal } = currentMission(h)
  const system = site && systems[site.system]
  const { pushing, progress } = view.heist!
  const due = deadline(view.heist!)
  const guard = site && theftWarning(h, site, view.heist!.scouts, t)
  const grip = thinGrip(view, t)
  const state = view.heist!.systemTarget?.status ?? view.heist!.project
  const taken = state === 'stolen'
  const missed = state === 'scored' || state === 'removed'
  const underway = site && progress > 0 && progress < raidGoal(h.job)
  const atRisk = site && !taken && !missed && prizeLane(site) === 'remote1'
  return <>
    <div className="raidHead"><span>{site ? t('Raid') + ' ' + h.stage + '/' + raidCount(h) : t('Finale')} · {t(catalogKey(name))}</span>
      <Pressure view={view} />
    </div>
    {grip && <p className="gripWarning">{t(catalogKey(grip.tip))}</p>}
    <h2 className="heistGoal">{!view.winner && (pushing || underway)
      ? <LessonContent>{pushing ? bonusGoal(view, t) : liveGoal(view, jeitinho, language)}</LessonContent>
      : <LessonText>{view.winner ? view.reason ?? 'Job over' : goal}</LessonText>}</h2>
    {site && system && !view.winner && <>
      {raceRaid(h) && <p>{due === undefined && t('No turn limit.') + ' '}{t('The Corp wins at')} {view.corp.goal} {t('points.')}</p>}
      {due !== undefined && <p>{t('Lockdown after Runner turn')} {due}. {timeLeft(view, due, t)}.</p>}
      {h.job === 'warehouse' && !progress && <p>{t('Empty Archives still counts.')}</p>}
      {h.job === 'vault' && <p><LessonText>One of the facedown cards in Servers 2 and 3 is an agenda.</LessonText></p>}
      {h.job === 'exchange' && <p>{t('Extra and repeat accesses count.')}</p>}
      {site.audit ? <p><LessonContent>{projectLocation(view.heist!, t)}</LessonContent>. {!missed && !taken && <LessonText>{(view.heist!.projectAdvancement ?? 0) >= 2
          ? 'The Corp can score it next turn.' : 'Only the original agenda counts.'}</LessonText>}</p>
        : site.job === 'evidence' && !progress && <p><LessonText>Server 1 starts with an agenda.</LessonText></p>}
      {guard && <p>{t('On theft ·')} <LessonContent>{guard}</LessonContent></p>}
      <Response h={h} scouted={view.heist!.scouted} />
      <div className="raidPrize">
        <div className="raidReward">
          <CardLink id={site.loot} note={t('Win')} />
          <span>{t(canDraft(h) ? 'Site loot or a trial.' : 'In your deck for this heist.')}</span>
        </div>
        {site.audit ? !missed && <p>
          <b><LessonContent>{taken ? t('Audit agenda payout.') : t('Optional') + ' · ' + bonusText(site, t)}</LessonContent></b>{' '}
          <LessonContent>{payloadText(undefined, t)}</LessonContent>{t('. Publishing recruits the Journalist.')}
        </p> : <>
          <CardLink id={prizeId(site)} note={t(taken ? 'Taken' : missed ? 'Unavailable' : 'Optional')} />
          {!missed && <p><LessonContent>{taken ? t('Win to keep it.') : state === 'archives' ? t('Steal from Archives before finishing.') :
            state === 'unknown' ? t('Location unknown.') : bonusText(site, t)}</LessonContent>{' '}
            <b>{t('Starts installed in remaining games.')}</b> {t(catalogKey(system.boon))}</p>}
        </>}
        {!taken && <p><b>+{safeExitCredits}{t('₡ in the finale')}</b> {t('if you win without it.')}</p>}
      </div>
      <p className="raidRisk"><LessonContent>{t(state === 'scored'
        ? 'The Corp scored and gets {system} in the finale.'
        : !atRisk ? 'If the Corp wins this raid, it gets {system} in the finale.'
        : 'If the Corp wins this raid or scores the agenda, it gets {system} in the finale.',
      { system: t(system.name) })}</LessonContent> <LessonText>{system.threat}</LessonText></p>
      <p>{t('A flatline or concession ends the heist.')}</p>
    </>}
    {h.job !== 'hq' && h.corp && <CorpBrief id={divisionFor(h)} faction={h.corp} />}
    {h.job === 'hq' && due !== undefined && !view.winner && <p>{t('Lockdown after Runner turn')} {due}. {timeLeft(view, due, t)}.</p>}
    {!site && jeitinho && <p>
      <b>{cardName('jeitinho')} · {view.runner.scored.filter(c => c.id === 'jeitinho').length}{t('/3 scored.')}</b>{' '}
      {t('Successful runs on all three centrals in one turn let you score an installed copy at turn end. Three copies win.')}
      {view.active === 'runner' && view.heist!.centralRuns && <>{' '}{t('Successful centrals this turn ·')} {view.servers
        .filter(s => view.heist!.centralRuns!.includes(s.id)).map(s => t(catalogKey(s.label))).join(', ') || t('none')}.</>}
    </p>}
    <GridReport h={h} />
    <LiveSystems view={view} />
  </>
}

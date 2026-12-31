import { display } from './i18n/slots.ts'
import { pending as pendingRequest, visibleLimit } from './disabled.ts'
import { catalogKey, formatMessage, type Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { overdriveId, overdriveRewards, overdriveTargets } from '../heist/overdrive.ts'
import { systems } from '../heist/systems.ts'
import { ArtReward } from './heistArt.tsx'
import { winCondition } from '../outcomes.ts'
import { useContext, useEffect, useLayoutEffect, useState } from 'react'
import { AccountStorage, local, stored } from './storage.ts'
import { plannedStarter, restoreHeistPlan, type HeistPlan, type RaidPlan } from './heistPlan.ts'
import { cards } from '../catalog.ts'
import { useCardArt } from './cards/artwork.ts'
import { handoff } from './heistMotion.ts'
import { HeistTips } from './heistTips.tsx'
import { SiteScene } from './art/SiteScene.tsx'
import { CorpBrief, RivalName } from './heistOpposition.tsx'
import { FinaleIntel, iceName } from './heistIntel.tsx'
import { boardCommand } from './client.ts'
import {
  bank, recruited, supplyFor, currentSignature, ended, featuredSignature, planHeist, raid, raidCount, trainingRaid, urgentAudit, heistEdition, jobName, jobNames, leadFor, leadsFor, maxSecurity, nextHeist, offers,
  usesRoster, rules, signatures, souvenirs, totalKits, usesEquipment, type Collection, type Heist, type Job, type RunnerKey,
} from '../heist/model.ts'
import { alternateFor, breakerSlot, choiceGains, equipmentFor, nextUnlock, rigFor, runnerFor, sideboardFor, spareBreakers, validGear, validSideboard } from '../heist/kits.ts'
import { Debrief } from './heistDebrief.tsx'
import { LootDraft } from './heistDraft.tsx'
import { bossFor, archiveGuard, corpPlans, planFor } from '../heist/plans.ts'
import { headquartersCredits, heistDeck, openingGrip, opensWithBoomerang, pinnedOpening, probeHost, prepCreditBonus, prepKit } from '../heist/rules.ts'
import { prepTurns, finaleTurns, timedFinale } from '../heist/timing.ts'
import { guestExpired, type Brief } from '../protocol.ts'
import type { View } from '../types.ts'
import type { SessionFrame } from './Frame.tsx'
import { factions as factionNames } from './deckPicker.tsx'
import { DeckButton, OpeningSlot, LeadPicker, Sideboard } from './heistLoadout.tsx'
import { Glyph, Icon } from './icons.tsx'
import { CardLink, Kit, HeistCard, HeistDetails, goals, useHeistText, type GearState, type HeistText } from './heistCards.tsx'
import { chooseLender, contactIds, network } from '../heist/contacts.ts'
import { raidServer } from './table/raidGoals.ts'
import { responseFor, finaleBudget } from '../heist/response.ts'
import { knownDefense, reinforced } from '../heist/reinforcement.ts'
import { breakerAdvice } from '../heist/lesson.ts'
import { district, districtFor, districts, freightCredits, localLift, nextChoices, routeChoices } from '../heist/routes.ts'
import { CollectionBook, Guide } from './heistCollection.tsx'
import { Invite, Response, currentMission, missionName } from './heistContracts.tsx'
import { routePreview } from './raidMap.tsx'
import { Crew, Briefing, Network } from './heistRoute.tsx'
import { levels } from './heistSymbols.ts'
import { identityName, Modal, two } from './shared.tsx'
import { LessonContent, LessonText } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'
import { RaidTrack, RaidBriefing, RaidResult } from './table/RaidBoard.tsx'
import { ObjectiveRoute } from './table/ObjectiveRoute.tsx'
import { raidRoute } from './table/objectiveProgress.ts'
import { PrepTimer } from './table/PrepTimer.tsx'
import { availableRunners, factionOf, kitCount, runnerIds, signaturesFor, stockLevel } from '../heist/roster.ts'
import { RunnerRoster } from './heistRunners.tsx'
import { City } from './heistCity.tsx'
import { debrief, HeistPath, SafehouseBrief } from './heistProgress.tsx'
import { RecordBook } from './heistRecords.tsx'
import './heist.css'
import './safehouse.css'
import './heistResponsive.css'

const icons = { warehouse: 'archives', lab: 'rd', relay: 'sound', evidence: 'folder', exchange: 'credits', vault: 'heist', switchyard: 'swap', skyhook: 'runner', sluice: 'archives', hq: 'hq' } as const
const hasJeitinho = (h: Heist) => h.signature === 'jeitinho' || h.loot.includes('jeitinho')
// Lobby games are newest first, just like the server's latestHeist.
// A retry can be at stage 1 of the same attempt as an abandoned finale.
export function pendingHeist(games: Brief[], collection: Collection) {
  const latest = games.find(m => m.heist && !guestExpired(m))
  return latest?.heist && !latest.heistAbandoned && latest.heist.attempt > collection.attempts ? latest : undefined
}

export function AbandonHeist({ match, close, complete }: {
  match: Brief; close: () => void; complete?: () => void
}) {
  const { t } = useLanguage()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  async function abandon() {
    if (busy) return
    setBusy(true)
    try {
      await boardCommand(match, 'abandonHeist')
      complete?.()
    } catch (e) {
      setBusy(false)
      setError(e instanceof Error ? e.message : 'Could not abandon the heist. Try again.')
    }
  }
  return <Modal label={t('Abandon heist')} close={() => { if (!busy) close() }}>
    <h2>{t('Abandon this heist?')}</h2>
    <p>{t('This discards your current loot and intel. Your Safehouse stays intact.')}</p>
    {error && <p role="alert">{t(catalogKey(error))}</p>}
    <div className="row">
      <button disabled={pendingRequest(busy)} onClick={close}>{t('Cancel')}</button>
      <button className="heistAbandonConfirm" disabled={pendingRequest(busy)} onClick={abandon}>
        {t(busy ? 'Abandoning…' : 'Abandon heist')}
      </button>
    </div>
  </Modal>
}

function usePlanKey() {
  return (useContext(AccountStorage) ?? 'guest') + '.heistPlan'
}

export function HeistHome({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { t, kitName, runnerName } = useHeistText()
  const { nav, profile, conn } = frame
  const c = profile.heist
  const [panel, show] = useState<'runners' | 'collection' | 'records'>()
  const close = () => show(undefined)
  const [newArt, reveal] = useState(() => 'newArt' in nav.route ? nav.route.newArt : undefined)
  const [contactsOpen, showContacts] = useState(false)
  const runners = availableRunners(c)
  const [abandon, askAbandon] = useState(false)
  const active = match?.heist
  const live = !!active && !match?.winner
  const completed = !!match && ended(match)
  const tier = maxSecurity(c)
  const crew = contactIds.filter(id => recruited(c, id))
  const stock = stockLevel(c)
  const upcoming = nextUnlock(stock)
  const progress = upcoming && `${stock}/${upcoming.count} ${t('signatures')}`
  const next = active && !live && !completed ? nextHeist(active, match?.winner === 'runner' ? raid(active)?.loot : undefined) : active
  const hasBrief = !!match || !c.attempts
  const attempted = active?.attempt ?? c.attempts + 1
  const caption = live ? t('Resume {name}', { name: t(catalogKey(currentMission(active).name)) })
    : match ? heistNext(match, c, t) : t(c.attempts ? 'Plan a heist' : 'Plan first raid')
  const last = nav.games.find(m => m.heist?.attempt === c.attempts && !m.heistAbandoned && ended(m))
  const key = usePlanKey()
  const [saved] = useState(() => stored<HeistPlan>(key, {}))
  const planned = plannedStarter(c, saved)
  const joined = c.attempts === 1 ? 'loup' : c.attempts === 2 ? 'shaper' : undefined
  const featured = active?.runner ?? planned.runner ?? joined ?? last?.heist?.runner ?? 'criminal'
  const signature = active?.signature ?? planned.signature
  return <main className="safehouse">
    <header className="hideout">
      <div>
        <small><Glyph name="heist" /> {t('Heist')} {two(attempted)} · {t(completed ? 'Debrief' : active ? 'In progress' : attempted < 3 ? 'Ready to plan' : districts[districtFor(attempted, c.citySeed)].name)}</small>
        <div className="heistHeading"><h1>{t('Safehouse')}</h1><HeistTips /></div>
        {!hasBrief && <p>{joined
          ? t('{name} joined your crew.', { name: runnerName(joined) }) + ' '
          : ''}{t('Starting signature')} · {kitName(signature)}</p>}
      </div>
      <div className="homeHeistActions">
        <button className="primary" onClick={() => live ? nav.watch(match!.id) : nav.go('heist')}>
          {caption}<Icon name="arrow" />
        </button>
        {active && !completed && <button className="bare heistAbandon" disabled={pendingRequest(!conn.online)}
          aria-haspopup="dialog" onClick={() => askAbandon(true)}>{t('Abandon heist')}</button>}
      </div>
    </header>
    {hasBrief && !contactsOpen
      ? <SafehouseBrief match={match} next={next} c={c} />
      : <City c={c} signature={signature} attempt={attempted} plan={active ? undefined : nav.planWith} />}
    <footer className="safeTools">
      {hasBrief ? <button className="safeProgress" aria-pressed={contactsOpen} onClick={() => showContacts(!contactsOpen)}>
        <Glyph name={contactsOpen ? 'back' : 'camp'} />{t(contactsOpen ? 'Overview' : 'Contacts')}
      </button> : <div className="safeProgress">
        {crew.length}/{contactIds.length} {t('contacts')} · {upcoming
          ? <Readout className="bare nextDeckUnlock" label="Next deck unlock"
              aria-label={`${progress} · ${t('Next deck unlock')}`} help={<>
                {t(catalogKey(upcoming.reward))}<br />
                {t('A signature is a card you choose for your opening hand in the first raid.')}
              </>}>
              {progress} <Glyph name="info" />
            </Readout>
          : t('Security') + ' ' + levels[tier - 1]}
      </div>}
      <button onClick={() => show('runners')} aria-haspopup="dialog"><Glyph name="runner" />{t('Runners')}<span>{runners.length}/{runnerIds.length}</span></button>
      <button data-heist-slot="collection" onClick={() => show('collection')} aria-haspopup="dialog"><Glyph name="deck" />{t('Collection')}</button>
      <button onClick={() => show('records')} aria-haspopup="dialog"><Glyph name="log" />{t('Records')}</button>
    </footer>
    {!!newArt?.length && <ArtReward ids={newArt} choice={profile} close={() => reveal(undefined)} />}
    {panel === 'runners' && <RunnerRoster c={c} current={featured} close={close} planning={!active}
      choose={active ? undefined : nav.planAs} />}
    {panel === 'records' && <RecordBook c={c} last={last} match={match} next={next} close={close}
      review={conn.online ? nav.watch : undefined} />}
    {panel === 'collection' && <CollectionBook choice={profile} collection={c} signature={signature}
      track={active ? undefined : job => nav.planWith(signature, undefined, job)}
      choose={active ? undefined : (id, as) => as ? nav.planAs(as, id) : nav.planWith(id)}
      migrated={!!profile.data.heist && !profile.data.heist.edition} close={close} />}
    {abandon && match && !completed && <AbandonHeist match={match} close={() => askAbandon(false)}
      complete={() => { askAbandon(false); nav.go('heist') }} />}
  </main>
}

function Route({ h }: { h: Heist }) {
  const { t } = useLanguage()
  const route: Job[] = [h.first, h.first === 'lab' ? 'warehouse' : 'lab', 'hq']
  return <ol className="heistRoute" aria-label={t('Heist route')}>
    {route.map((job, i) => <li key={job} aria-current={i + 1 === h.stage ? 'step' : undefined}
      data-past={i + 1 < h.stage || undefined}>
      <Icon name={icons[job]} />{t(jobNames[job])}
    </li>)}
  </ol>
}

function commanderTitle(boss: NonNullable<ReturnType<typeof bossFor>>, response: ReturnType<typeof responseFor>, { t, cardName }: HeistText) {
  const lane = boss.ready === 'remote1' && response?.triggered ? response.target : boss.ready
  return [identityName(cardName(boss.identity)), boss.scoredAgenda && t('1 pt'), t('{server} ice rezzed', { server: raidServer(lane, t) })]
    .filter(Boolean).join(' · ')
}

function Intel({ h, view, fitting }: { h: Heist; view?: View; fitting?: boolean }) {
  const language = useHeistText()
  const { t } = language
  const earned = view?.heist
  if (earned?.scouts) h = { ...h, scouts: earned.scouts, dossier: { plan: earned.plan, ice: earned.ice } }
  const plan = planFor(h, language)
  const archives = archiveGuard(h)
  const ice = h.dossier?.ice
  const boss = bossFor(h)
  const response = responseFor(h, view?.heist?.scouted)
  const moved = response?.triggered && response.target
  const security = !h.sites && fitting && h.security > 1
  const ids = [...new Set([...h.intel, ...(view?.heist?.intel ?? []), ...Object.values(h.scouts ?? {}).filter(id => id !== null)])]
  const status = (s: 'hq' | 'rd') => view?.heist?.scouted?.includes(s) ? 'Report pending' :
    h.job === 'hq' ? 'Unknown' : s === 'hq' ? 'Breach HQ' : 'Breach R&D'
  return <section className="heistIntel">
    <small>{t('Finale intel')}</small>
    {h.job === 'hq' && <Response h={h} />}
    {boss && <section className="raidBoss">
      <h3>{commanderTitle(boss, response, language)}</h3>
      <div>
      <CardLink id={boss.identity} note={t('Commander')} />
      {boss.scoredAgenda && <CardLink id={boss.scoredAgenda} note={t('Scored · 1 pt')} />}
      <span>{language.names(t(boss.summary))}</span></div>
    </section>}
    {h.corp && h.division && !boss && (!view || h.job === 'hq') && <CorpBrief id={h.division} faction={h.corp} />}
    {usesEquipment(h) && <div className="heistSignals">
      <span><small>{t('Corp plan')}</small><strong>{t(plan?.title ?? status('hq'))}</strong>
        {plan && t(plan.focus)}</span>
      <span><small><LessonText>Main ice</LessonText></small><strong>{t(ice ?? status('rd'))}</strong>
        {ice && <>{t('11 of 15 · Starts on')} {raidServer(moved || 'remote1', t)}</>}</span>
    </div>}
    {h.edition && (h.security > 1 || reinforced(h, 'hq') || reinforced(h, 'rd')) && <div className="heistLinks heistGuards" aria-label={t("Starting ice")}>
      {(['hq', 'rd'] as const).map(server => {
        const name = server === 'hq' ? 'HQ' : 'R&D', id = knownDefense(h, server)
        return id ? <CardLink key={server} id={id} note={t(name) + (moved === server ? ' ' + t('inner') : '') + ' · ' + t(catalogKey(cards[id].subtypes[0]))} /> :
          <span key={server}><LessonContent>{t(name) + ' · ' + t(id === null ? (moved === server ? 'Diverted ice only' : 'No ice') : view?.heist?.scouted?.includes(server) ? 'Pending' : 'Unknown')}</LessonContent></span>
      })}
      {archives && (archives.ice
        ? <CardLink id={archives.ice} note={t('Archives') + ' · ' + t(catalogKey(cards[archives.ice].subtypes[0]))} />
        : <span><LessonText>Archives · Ice</LessonText></span>)}
    </div>}
    {!usesEquipment(h) && h.security === 1 && <p>{t('No starting ice. The same ice can appear at every site.')}</p>}
    {(!!ids.length || plan || security) && <section>
      <h3>{[security && t(rules[h.rule].title), plan && t('Corp plan'), !!ids.length && t('Known ice')].filter(Boolean).join(' · ')}</h3>
      {security && <SecurityRule h={h} />}
      {plan && <p><LessonContent>{plan.summary}</LessonContent></p>}
      <div className={'heistLinks' + (fitting ? ' heistIceList' : '')}>{ids.map(id => {
        const card = cards[id]
        // Printed values only. The Corp can still advance or modify the ice.
        const n = card.text.match(/\[subroutine\]/g)?.length ?? 0
        const note = fitting && card.strength != null && n
          ? t(catalogKey(card.subtypes[0])) + ' · ' + t('Base') + ' ' + card.strength + ' · ' + n + ' ' + t(n === 1 ? 'sub' : 'subs')
          : t(catalogKey(card.subtypes[0]))
        return <CardLink key={id} id={id} note={note} />
      })}</div>
    </section>}
  </section>
}

function SecurityRule({ h }: { h: Heist }) {
  const { t } = useLanguage()
  const sites = h.security !== 3 ? (h.edition ? 'HQ or R&D' : 'HQ')
    : archiveGuard(h) ? 'R&D and Archives'
    : h.edition === 5 && h.corp === 'jinteki' && !h.dossier?.plan ? 'R&D and one other central'
    : 'HQ and R&D'
  return h.security === 1 ? null : <p>
    <b>{t(rules[h.rule].title)}</b> · {t(rules[h.rule].text)}
    {' '}{t('Starting ice on {servers}.', { servers: t(sites) })}
  </p>
}

function Opening({ h }: { h: Heist }) {
  const { t, names } = useLanguage()
  const hq = h.job === 'hq'
  const pinned = pinnedOpening(h)
  const { rig, hand, credits } = hq
    ? { rig: rigFor(h), hand: openingGrip(h), credits: headquartersCredits(h) } : prepKit(h)
  return <section className="heistOpening">
    <div className="openingLabel">
      <small>{t('Opening hand ·')} {credits}₡</small>
      {pinned && <span>{t('+ 3 drawn · Redraw once')}</span>}
    </div>
    <div className="heistLinks" data-pinned={pinned || undefined}>{hand.map((id, i) =>
      <CardLink key={i} id={id} note={pinned ? t(i === 0 ? leadsFor(h).length > 1 ? 'Lead' : 'Signature' : 'Support') : undefined} />)}
    </div>
    {!pinned && hq && <p>{t('A mulligan reshuffles your hand.')}</p>}
    {!!rig.length && <><small>{t('Installed')}</small>
      <div className="heistLinks">{rig.map(id => <CardLink key={id} id={id} />)}</div></>}
    {hq && hasJeitinho(h) && <p>{names(t('Successful runs on all three centrals let you score Jeitinho at turn end. Three copies win.'))}</p>}
  </section>
}

function PrepInfo({ h }: { h: Heist }) {
  const { t } = useLanguage()
  const loot = offers(h)
  if (h.bonusCard && !h.bonus) loot.push(h.bonusCard)
  return <>
    <small>{t('Pick one on success')}{h.edition && ' · +' + prepCreditBonus + ' ' + t('finale credits')}</small>
    <div className="heistPrizes">{loot.map(id => <HeistCard key={id} id={id} preview
      note={id === h.bonusCard ? t('Bonus') : undefined} unlock={currentSignature(h, id)} />)}</div>
    <section>
      <h3>{t('Risks & rewards')}</h3>
      {h.job === 'warehouse' && <p>{t('Both breaches can count on the same turn.')}</p>}
      {h.bonusCard && <p>{t('Finish early and you can risk this job’s rewards. Breach Server 1 before lockdown to add the bonus card to your choices.')}</p>}
      <p>{t('Miss the deadline and you move on without this job’s rewards. Flatlining or conceding ends the heist. You can still keep one new signature from earlier loot.')}</p>
      {usesEquipment(h) && <p>{t('At Headquarters, choose two cards to start installed. Win the finale to unlock higher security.')}</p>}
      <p>{t('You can leave and resume. During a raid, you can rewind your decisions until a reveal, a random outcome or the Corp’s next move.')}</p>
    </section>
  </>
}

function Mission({ h, pushing }: { h: Heist; pushing?: boolean }) {
  const { t } = useLanguage()
  return <>
    <small className="heistClock"><Glyph name={h.job === 'hq' ? 'credits' : 'lock'} /> {h.job === 'hq'
      ? t('{n} starting credits', { n: headquartersCredits(h) }) : t('Lockdown after {n} Runner turns', { n: prepTurns })}</small>
    <h2 className="heistGoal"><LessonText>{pushing ? 'Breach Server 1.' : goals[h.job]}</LessonText></h2>
    {h.job === 'hq' ? <SecurityRule h={h} /> : <>
      {usesEquipment(h) && <p>{t('Breach HQ to reveal the Corp’s plan or R&D for its main ice type.')}</p>}
      {h.edition === 2 && h.security >= 2 && <p>{t('Breach HQ or R&D to reveal its starting ice in the finale.')}</p>}
      <PrepInfo h={h} />
    </>}
    <Opening h={h} />
  </>
}

export function HeistTracker({ heist: h, view, details }: { heist: Heist; view: View; details: () => void }) {
  const { t, title: cardTitle } = useLanguage()
  if (h.sites) return <RaidTrack h={h} view={view} details={details} jeitinho={hasJeitinho(h)} />
  const { pushing, progress, ice, plan } = view.heist!
  const route = raidRoute(view)
  const title = view.winner ? t(jobNames[h.job]) : h.job === 'hq' ? (hasJeitinho(h) ? t('7 points or {card}', { card: cardTitle({ id: 'jeitinho' }) }) : t('Steal 7 points'))
    : pushing ? t('Breach Server 1') : progress === 2 ? t('Leave or push?') : h.job === 'lab' ? t('R&D') + ' · ' + progress + '/2 ' + t('turns')
    : t(progress ? 'Breach HQ' : 'Breach Archives')
  return <button className="objectiveTrack" aria-haspopup="dialog" onClick={details} title={t(catalogKey(goals[h.job]))}>
    <span className="objectiveHead">
      <span>{h.job === 'hq' && <Glyph name="diamond" />} {t(jobNames[h.job])}</span>
      {h.job === 'hq' ? <span>{view.turn ? t('Turn') + ' ' + view.turn : t('Setup')}</span> : <PrepTimer view={view} />}
    </span>
    <span className="objectiveBody" aria-live="polite">
      {route ? <ObjectiveRoute stops={route} progress={progress} /> : <strong>{title}</strong>}
      {h.job !== 'hq' && (plan || ice) && <span className="checks">
        {[plan && t(corpPlans[plan].title), ice && t('Main ice') + ' · ' + t(ice)].filter(Boolean).join(' · ')}
      </span>}
      {h.job === 'hq' && h.security >= 2 && <span className="checks">{t(rules[h.rule].title)}</span>}
    </span>
  </button>
}

export function HeistObjective({ heist: h, view }: { heist: Heist; view: View }) {
  const { t } = useLanguage()
  return <section className="heistObjective">
    {h.sites && view.heist ? <RaidBriefing h={h} view={view} jeitinho={hasJeitinho(h)} /> : <>
      <h3>{t(jobNames[h.job])} · {h.stage}/{raidCount(h) + 1}</h3>
      <Mission h={h} pushing={view.heist?.pushing} />
    </>}
    <Intel h={h} view={view} />
    <Signature h={h} />
  </section>
}

export function heistNext(m: Brief, collection?: Collection, t: Translate = formatMessage) {
  if (!collection || !m.heist || m.heistAbandoned) return t('Heist')
  if (ended(m)) return t(souvenirs(collection, m.heist).length ? 'Keep a card' : 'View debrief')
  if (m.heist.sites) {
    if (m.winner === 'runner' && raid(m.heist)?.trial) return t('Choose loot')
    if (m.heist.stage === raidCount(m.heist)) return t('Choose equipment')
    const choices = nextChoices(m.heist)
    return choices.length === 1 ? t('Continue to {name}', { name: t(missionName(choices[0])) }) : t('Choose next raid')
  }
  return t(m.winner === 'runner' ? 'Choose loot' :
    m.heist.stage === 2 && usesEquipment(m.heist) ? 'Choose equipment' : 'Next job')
}

export function HeistResult({ m }: { m: Brief }) {
  const { t } = useLanguage()
  if (m.heistAbandoned) return null
  const h = m.heist!
  const site = raid(h)
  if (!ended(m) && site) {
    const won = m.winner === 'runner'
    const after = nextHeist(h, won ? site.loot : undefined)
    return <RaidResult site={after.sites!.find(s => s.job === h.job)!} heist={h} after={after} condition={winCondition(m)} />
  }
  return <>
    {winCondition(m) === 'lockdown' && timedFinale(h) && m.score && <p>
      {t('You stole')} {m.score.runner} {t('of 7 points before the end of turn')} {finaleTurns}.
    </p>}
    {!ended(m) && <p>{m.winner === 'runner'
      ? t('Choose one loot card.') + (h.edition ? ' ' + t('You earned {n} extra credits for the finale.', { n: prepCreditBonus }) : '')
      : t('No loot this time. Your intel carries over.')}</p>}
  </>
}

function Signature({ h, change }: { h: Heist; change?: () => void }) {
  const { t } = useLanguage()
  return <>
    <div className="heistTitle"><small>{t(leadFor(h) === h.signature ? 'Signature · Starts in hand' : 'Starting signature')}</small>
      {change && <button className="bare" onClick={change}>{t('Change')} <Glyph name="swap" /></button>}
    </div>
    <HeistCard h={h} id={h.signature} unlock={h.edition && h.signature} />
    {!!h.loot.length && <div className="heistLinks">
      {h.loot.map(id => <CardLink key={id} id={id} note={t(id === leadFor(h) ? 'Lead · Starts in hand' : 'Loot')} />)}
    </div>}
    {!!h.edition && <section>
      <h3>{t(usesRoster(h) ? 'Signature preset' : 'Support cards')}</h3>
      <Kit h={h} id={h.focus ?? h.signature} />
      <CardLink id={runnerFor(h).identity} note={t('Runner')} />
    </section>}
  </>
}

function Refit({ h, choose }: { h: Heist; choose: (id: string) => void }) {
  const { t } = useLanguage()
  const { kitName } = useHeistText()
  const active = h.focus ?? h.signature
  return <section>
    <h3>{t('Refit ·')} {kitName(active)}</h3>
    <div className="heistLinks" role="group" aria-label={t('Support kit')}>
      {[h.signature, ...h.loot].map(id => <button key={id} onClick={() => choose(id)}
        aria-pressed={active === id}>{kitName(id)}</button>)}
    </div>
    <Kit h={h} id={active} />
  </section>
}

function Equipment({ h, pending, choose, intel, pack }: {
  h: Heist; pending?: string; choose: (id: string) => void; intel: () => void; pack: () => void
}) {
  const { t, kitName, names, list } = useHeistText()
  const gear = h.gear!
  const deck = validGear(gear, h) ? heistDeck(h).cards : undefined
  const omitted = deck && [...runnerFor(h).breakers, 'mutual_favor'].filter(id => !deck[id])
  const rig = rigFor(h)
  const spares = spareBreakers(h)
  const sideboard = usesRoster(h) ? sideboardFor(h) : []
  const spare = sideboard.find(id => spares.includes(id))
  const options = equipmentFor(h)
  const tools = options.filter(id => !breakerSlot(h, id))
  const intelClass = h.dossier?.ice
  const pick = (id: string) => {
    const installed = gear.includes(id)
    const states: GearState[] = []
    if (installed) states.push('installed')
    if (sideboard[0] === id) states.push('support')
    else if (sideboard.includes(id) || (deck && deck[id] > Number(installed))) states.push('deck')
    if (deck && !deck[id]) states.push('out')
    return <HeistCard key={id} id={id} states={states} selected={installed} pending={pending === id} select={() => choose(id)} />
  }
  const used = rig.reduce((total, id) => total + (cards[id].memory ?? 0), 0)
  return <section>
    <div className="heistTitle gearHeading">
      <h2><Readout className="bare gearHelp" label="Install two cards for free"
        help="Two different breaker types, or one breaker and a tool.">
        {t('Install two cards for free')} <Glyph name="info" />
      </Readout></h2>
      <strong aria-live="polite"><Glyph name="memory" /> {4 - used} {t('MU free')}</strong>
    </div>
    <div className="gearOptions">
      {h.sites && <button className="bare mobileGearIntel" aria-haspopup="dialog" onClick={intel}>
        {intelClass ? t(iceName(intelClass)) + ' · ' + t('11 of 15') : t('Main ice unknown')} {t('· Finale intel')} <Glyph name="arrow" />
      </button>}
      {!!spares.length && <button className="packSpare" aria-haspopup="dialog" disabled={visibleLimit(!!pending, 'selection')}
        onClick={e => { e.currentTarget.focus({ preventScroll: true }); pack() }}>
        <Glyph name={spare ? 'swap' : 'plus'} />{t(spare ? 'Change spare' : 'Pack spare')}
      </button>}
    </div>
    {probeHost(h) && <p>{t('Ghost Probe · Patched onto')} {kitName(probeHost(h)!)} {t('while installed.')}</p>}
    {rig.includes('coalescence') && <CardLink id="coalescence" note={t('Already installed · 2 counters')} />}
    <div className="heistGear" role="group" aria-label={t("Equipment")}>
      {(['barrier', 'code gate', 'sentry'] as const).map(ice => {
        const { id, against } = breakerAdvice(h, ice)
        const alt = alternateFor(h, id)
        const label = t('Break {type}', { type: t(catalogKey(against)) })
        return <div className="heistLane" key={ice} role="group" aria-label={label}>
          <small>{label}</small>
          {pick(id)}{alt && pick(alt)}
        </div>
      })}
      <div className="heistLane gearTools" role="group" aria-label={t("Tools")}>
        <small>{t(tools.length > 1 ? 'Tools' : 'Tool')}</small>
        {tools.map(pick)}
      </div>
    </div>
    <span className="srOnly" role="status">{!!omitted?.length && t('Left out of your Headquarters deck · {cards}', { cards: display(list(omitted.map(kitName))) })}</span>
    <div className="heistLinks gearFallbacks">
      {opensWithBoomerang(h) && <small>{names(t('Boomerang starts in hand'))}</small>}
      {Object.entries(runnerFor(h).fallbacks).map(([id, n]) => <CardLink key={id} id={id} note={n + '×'} />)}
      {omitted?.includes('mutual_favor') && <CardLink id="mutual_favor" state="out" />}
    </div>
    {!h.sites && <Opening h={h} />}
  </section>
}

export function HeistScreen({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const language = useHeistText()
  const { t, kitName } = language
  const { profile, nav, conn } = frame
  const art = useCardArt()
  const c = profile.heist
  const previous = match?.heist
  const done = !!match && ended(match)
  const resume = !!match && !match.winner
  const key = usePlanKey()
  const [start] = useState(() => match ? undefined :
    restoreHeistPlan(c, stored<HeistPlan>(key, {}), nav.route.page === 'heist' ? nav.route : {}))
  const [between] = useState(() => {
    if (!match || !previous?.sites || done || resume) return
    const saved = stored<RaidPlan>(key + '.next', {})
    return saved.match === match.id ? saved : undefined
  })
  const [review, setReview] = useState(start?.replaced)
  const [signature, select] = useState(start?.signature ?? featuredSignature(c))
  const last = nav.games.find(m => m.heist?.attempt === c.attempts)?.heist
  const [runnerPick, setRunner] = useState(start?.runner)
  // On reload the collection can arrive before the lobby's match list.
  const requestedRunner = runnerPick ?? last?.runner ?? 'criminal'
  const runner = availableRunners(c).includes(requestedRunner) ? requestedRunner : 'criminal'
  const starters = signaturesFor(c, runner)
  const [sideboard, edit] = useState(start?.sideboard ?? between?.sideboard)
  const [security, level] = useState(start?.security)
  const [path, trace] = useState(start?.path ?? (Array.isArray(between?.path) ? between.path : []))
  const [destination, choose] = useState(start?.destination ?? between?.destination)
  const [selectedContact, invite] = useState(start?.invitation)
  const [sponsor, setSponsor] = useState(start?.sponsor)
  const contact = selectedContact && recruited(c, selectedContact) ? selectedContact : undefined
  const lender = chooseLender(c, contact, sponsor)
  const [loan, borrow] = useState<string>()
  const [reward, pick] = useState(between?.reward)
  const [focus, refit] = useState<string>()
  const [lead, setLead] = useState(between?.lead)
  const [book, showBook] = useState(false)
  const [abandoning, askAbandon] = useState(false)
  const [selectingKit, pickKit] = useState(false)
  const [starter, previewStarter] = useState<{ signature: string; runner: RunnerKey }>()
  const [pending, replace] = useState<string>()
  const [spareMenu, showSpares] = useState(false)
  const [preparing, prepare] = useState(false)
  const [scouting, showIntel] = useState(false)
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [preparing])

  const options = !previous ? [] : done ? souvenirs(c, previous) :
    match.winner === 'runner' ? offers(previous) : []
  const draft = previous && !done && options.length === 2 && raid(previous)?.trial
  const unlockFor = (id: string) => previous && !done ? currentSignature(previous, id) : id
  const picked = reward && options.includes(reward) ? reward : draft ? options[0] : previous?.bonus && !done ? options.at(-1) :
    options.find(id => !c.unlocked.includes(unlockFor(id))) ?? options[0]

  const tier = maxSecurity(c)
  const next = !previous ? { ...planHeist(starters.includes(signature) ? signature : featuredSignature(c),
    security && security <= tier ? security : tier, c, destination, contact), ...supplyFor(c), ...(lender && { lender }), runner, corp: undefined }
    : done || resume ? previous : nextHeist(previous, picked, focus, destination)
  const finale = !done && !resume && usesEquipment(next) && next.job === 'hq'
  const [gear, equip] = useState(() => {
    const saved = between?.gear
    return finale && Array.isArray(saved) && (saved.length === 1 && equipmentFor(next).includes(saved[0]) ||
      validGear(saved, next)) ? saved : []
  })
  const fitting = finale && (!!next.sites || preparing || !picked)
  const editable = usesRoster(next) && !done && !resume
  const usable = editable && validSideboard(sideboard, next)
  const canLead = editable && leadsFor(next).length > 1
  const h = {
    ...next, ...(finale && { gear }), ...(usable && { sideboard }),
    ...(canLead && lead && leadsFor(next).includes(lead) && { lead }),
    ...(!pinnedOpening(next) && editable && next.job === 'relay' && loan && runnerFor(next).breakers.includes(loan) && { gear: [loan] }),
  }
  // A played raid owns its loadout. Keep pending edits for its successor
  // separate so earned loot and finale gear never enter a fresh attempt.
  useEffect(() => {
    if (match || review) return
    const plan: HeistPlan = {
      attempt: c.attempts + 1, citySeed: c.citySeed, runner: runnerPick ?? (sideboard ? runner : undefined),
      signature: starters.length > 1 || sideboard ? h.signature : undefined, security: tier > 1 ? security : undefined,
      sideboard, invitation: contact, sponsor, lender, destination, path,
    }
    local.set(key, JSON.stringify(plan))
  }, [key, match, review, c.attempts, c.citySeed, runnerPick, runner, starters.length, h.signature, security, tier,
    sideboard, contact, sponsor, lender, destination, path])
  useEffect(() => {
    if (!match || !editable || !previous?.sites) return
    const plan: RaidPlan = { match: match.id, destination, path, sideboard, lead, reward, gear }
    local.set(key + '.next', JSON.stringify(plan))
  }, [key, match?.id, editable, destination, path, sideboard, lead, reward, gear])
  const isTool = (id: string) => !breakerSlot(h, id)
  const gains = editable && previous ? choiceGains(previous, h) : []
  const canRefit = !!previous && !done && !resume && h.edition === 2 && h.loot.length > 0
  const banked = done ? bank(c, match, picked) : c
  const mission = currentMission(h)
  const liveRaid = !done && mission.site
  const preview = liveRaid && !resume ? routePreview(h, path) : []
  const targets = !liveRaid ? [] : resume ? [liveRaid] : routeChoices(h)
  const gearHint = gear.some(isTool) ? 'Pick a breaker' : gear.length ? 'Pick one more' : 'Pick two cards'
  const action = fitting && !validGear(gear, h) ? t(gearHint) :
    done ? picked ? t('Keep {card}', { card: kitName(picked) }) : t('Return to Safehouse') :
    finale && !fitting ? t('Choose equipment') :
    !resume && targets.length ? <span className="raidVariants">{targets.map(site =>
      <span key={site.job} inert={site.job !== h.job}>{t('Enter {name}', { name: t(urgentAudit(h, site) ? 'urgent Audit' : missionName(site)) })}</span>
    )}</span> :
    t(resume ? 'Resume {name}' : 'Enter {name}', { name: t(catalogKey(mission.name)) }) +
      (!resume && timedFinale(h) ? ' · ' + finaleTurns + ' ' + t('turns') : '')

  const lockedSignature = !!previous || starters.length === 1
  const proposed = starter && { ...planHeist(starter.signature, h.security, c, destination, contact), runner: starter.runner }
  const slots = (loadout: Heist) => {
    const list = sideboardFor(loadout)
    return [...new Set(list)].map(id => list.filter(card => id === card).length + '× ' + kitName(id)).join(' · ')
  }

  function changeStarter(id: string, as = runner) {
    if (h.signature === id) {
      if (h.runner === as) return pickKit(false)
      const current = sideboardFor(h)
      const proposed = sideboardFor({ ...h, runner: as, sideboard: undefined })
      if (proposed.every((card, i) => card === current[i])) {
        setRunner(as)
        edit(undefined)
        return
      }
    }
    previewStarter({ signature: id, runner: as })
  }

  function chooseLoot(id: string) {
    if (canRefit && focus === picked) refit(id)
    if (draft && lead === picked) setLead(id)
    pick(id)
  }
  function chooseGear(id: string) {
    if (gear.includes(id)) {
      equip(pending ? gear.map(old => old === id ? pending : old) : gear.filter(old => old !== id))
      replace(undefined)
    } else if (gear.some(item => breakerSlot(h, item) === breakerSlot(h, id))) {
      // One slot per ice class and one shared slot for the three tools.
      equip(gear.map(item => breakerSlot(h, item) === breakerSlot(h, id) ? id : item))
      replace(undefined)
    } else if (gear.length === 2) replace(pending === id ? undefined : id)
    else equip([...gear, id])
  }
  function advance(button: HTMLButtonElement) {
    if (done) {
      const awards = banked === c ? [] : overdriveRewards(match).filter(id => !profile.data.cardStyles?.unlocked.includes(id))
      if (picked && banked !== c && !awards.length) {
        const source = button.closest('main')?.querySelector('.heistChoices [data-selected] .heistArt')
        handoff(source ?? button, art(cards[picked].art), 'collection')
      }
      profile.setHeist(banked, awards)
      nav.debrief(awards)
    }
    else if (resume) nav.watch(match.id)
    else if (finale && !fitting) prepare(true)
    else if (match) nav.solo({ heist: { previous: match.id, job: h.sites && h.job !== 'hq' ? h.job : undefined,
      reward: picked, focus: h.focus, ...(canLead && { lead: leadFor(h) }), gear: h.gear, sideboard: h.sideboard } })
    else nav.solo({ heist: { edition: heistEdition, ...(c.attempts > 0 && { contact, lender, collection: c }), runner, sideboard: h.sideboard, signature: h.signature, security: h.security, gear: h.gear, job: h.first, attempt: h.attempt } })
  }

  const choosing = !!picked && !fitting && !done && !h.sites
  const map = district(h)
  const routeTitle = map !== 'river' ? districts[map].name : trainingRaid(h) ? 'Your first heist' :
    h.stage === 1 ? 'Plot your route' : h.stage === raidCount(h) ? 'Last target' : 'Next target'
  const heading = done ? debrief(match) : fitting ? (h.sites ? 'Headquarters' : 'Choose equipment') :
    choosing ? 'Choose one loot card' : h.sites && !resume && h.job !== 'hq' ? routeTitle : jobName(h)
  const choices = choosing && <div className="heistChoices" role="group" aria-label={t("Loot")}>
    {options.map(id => {
      const kit = unlockFor(id)
      const note = (id === previous?.bonusCard ? 'Bonus · ' : '') + (c.unlocked.includes(kit) ? 'Owned' : 'New')
      return <HeistCard key={id} id={id} selected={id === picked} select={() => chooseLoot(id)}
        note={t(catalogKey(note))} h={h} unlock={kit} />
    })}
  </div>

  const boss = fitting && bossFor(h)
  const prints = fitting ? overdriveTargets(h).filter(id => !profile.cardStyles.unlocked.includes(overdriveId(id))) : []

  const introduction = liveRaid && trainingRaid(h) && !resume
  return <main className="heistSheet" data-raid={h.sites ? h.job : undefined} data-intro={introduction || undefined}>
    <header>
      {h.sites && (done || fitting) && <SiteScene job={done ? 'homecoming' : 'headquarters'} />}
      <div>{!introduction && <small>{h.corp && <><RivalName h={h} faction={h.corp} /> · </>}{t('Heist')} {two(h.attempt)} {t('· Security')} {levels[h.security - 1]}</small>}
        <div className="heistHeading"><h1>{t(heading)}</h1>{!resume && !done && <HeistTips />}</div>
        {introduction && <p>{t('Three raids for loot. Then race to 7 agenda points.')}</p>}
      </div>
      <button aria-haspopup="dialog" onClick={() => showBook(true)}
        aria-label={!c.attempts ? t('Heist guide') : t('Collection') + ' · ' + t('Signatures') + ' ' + kitCount(c) + '/' + totalKits}>
        {!c.attempts ? <><Glyph name="guide" /> {t('Guide')}</> :
          <><Glyph name="deck" /> <span>{t('Collection')}</span> {kitCount(c)}/{totalKits}</>}
      </button>
      <div className="heistRunInfo">
        {!h.sites ? <Route h={choosing && previous ? previous : h} /> :
          <HeistPath h={h} winner={done ? match?.winner : undefined} />}
        {draft ? <LootDraft key={match!.id} before={previous!} options={options} picked={picked!} choose={chooseLoot}
          chosen={reward === picked} owned={c.unlocked.includes(options[0])} /> :
          previous && h.sites && <span className="raidByline">{language.runnerName(runnerFor(h))} · {kitName(h.signature)}</span>}
        {match && !done && <button className="bare heistAbandon" aria-haspopup="dialog"
          disabled={pendingRequest(!conn.online)} onClick={() => askAbandon(true)}>{t('Abandon heist')}</button>}
      </div>
    </header>

    {!previous && <Crew h={h} c={c} runner={id =>
      changeStarter(signaturesFor(c, id).includes(h.signature) ? h.signature : featuredSignature(c), id)} level={level} />}
    {liveRaid ? <Briefing h={h} preview={preview} trace={trace} choices={targets} collection={c} target={!previous ? destination : undefined} choose={resume ? undefined : choose} borrow={resume || pinnedOpening(h) ? undefined : borrow}
      invite={!previous && <Invite c={c} h={h} contact={contact} sponsor={sponsor}
        set={(choice, cards) => {
          invite(choice.contact)
          setSponsor(choice.sponsor)
          edit(cards)
          if (choice.contact !== contact) {
            trace([])
            choose(choice.contact ? network[choice.contact].job : h.first)
          }
        }} />}
      intel={<Intel h={h} />} opening={(introduction || !editable || !pinnedOpening(h)) && <Opening h={h} />} /> : <div className="heistGrid" data-fitting={fitting || undefined} data-debrief={done || undefined}>
      {done ? <Debrief match={match} games={nav.games} before={c} after={banked}
        options={options} picked={picked} choose={chooseLoot} /> : fitting ? <>
        <Equipment h={h} pending={pending} choose={chooseGear} intel={() => showIntel(true)} pack={() => showSpares(true)} />
        <aside>
          <div className="heistTitle">
            <strong>{t('You')} {headquartersCredits(h)}₡{localLift(h) && ' (' + t('lift') + ' +' + freightCredits + ')'} {t('· Corp')} {finaleBudget(h)}₡ · {timedFinale(h) ? t('7 points by turn {n}', { n: finaleTurns }) : t('Play to 7')}</strong>
            {picked && !h.sites && <button className="bare" onClick={() => { replace(undefined); prepare(false) }}>
              <Glyph name="back" />{t('Change loot')}
            </button>}
          </div>
          {h.sites ? <>
            <FinaleIntel h={h} open={() => showIntel(true)} />
            {boss && <p className="gearCommander">{commanderTitle(boss, responseFor(h), language)}</p>}
            <Response h={h} />
            <Network h={h} compact />
            {scouting && <Modal label={t("Finale intel")} close={() => showIntel(false)}>
              <Intel h={h} fitting />
              <Opening h={h} />
            </Modal>}
          </> : <Intel h={h} fitting />}
          {!!prints.length && <p><b>{t('Win to unlock Overdrive')}</b> · {prints.map(id => t(systems[id].name)).join(', ')}</p>}
          {h.security >= 3 && h.caches === raidCount(h) && <p><b>{t('Win here for a Perfect heist.')}</b></p>}
        </aside>
      </> : choosing ? <>
        <section>
          <small>{t(debrief(match!))}{h.edition && ' · +' + prepCreditBonus + ' ' + t('finale credits')}</small>
          <p>{t(canRefit ? 'Add one card. You can change your support kit.' : 'Your pick starts in hand next job.')}</p>
          {choices}
          {editable && <small>{kitName(picked!)} · {t('{n} new choices', { n: 2 })}</small>}
          {canRefit && <Refit h={h} choose={refit} />}
          <section>
            <h3>{t('Deck changes')}</h3>
            <p>{t('Two copies replace')} {kitName(previous?.loot.length ? 'verbal_plasticity' : 'side_hustle')}.
              {picked === 'jeitinho' && ' ' + language.names(t('A third Jeitinho replaces one Daily Casts.'))}
              {usesEquipment(h) && h.edition !== 5 && ' ' + t('Your signature and its support cards stay in the deck.')}</p>
          </section>
        </section>
        <aside>
          <small>{t('Next ·')} {t(jobNames[h.job])}</small>
          <h3>{t(catalogKey(goals[h.job]))}</h3>
          {h.job !== 'hq' && <p>{prepTurns} {t('Runner turns before lockdown.')}</p>}
          <Intel h={h} />
          {!finale && <Mission h={h} />}
        </aside>
      </> : <>
        <section>
          {h.sites ? <><h2>{t(catalogKey(goals.hq))}</h2><Network h={h} /><Opening h={h} /></> : <Mission h={h} />}
          {canRefit && <Refit h={h} choose={refit} />}
        </section>
        <aside>
          <Signature h={h} />
          <Intel h={h} />
        </aside>
      </>}
    </div>}

    <footer className="heistActions">
      {editable && !pending && <section className="openingPair" aria-label={t('Opening hand')}
        data-heist-tip={pinnedOpening(h) && !canLead ? 'hand' : undefined}>
        <div className="openingStats"><strong>{t('Opening hand ·')} {h.job === 'hq' ? headquartersCredits(h) : prepKit(h).credits}₡</strong>
          {pinnedOpening(h) && <span>{t('2 chosen + 3 drawn')}</span>}</div>
        {canLead ? <LeadPicker h={h} choose={setLead} fresh={!!previous && h.loot.length > previous.loot.length} /> :
          <OpeningSlot kind="signature" id={h.signature} fixed={lockedSignature} choose={() => pickKit(true)} />}
        <Sideboard h={h} gains={gains} reset={!!sideboard && !usable} save={edit}
          sparesFirst={spareMenu} closeSpares={() => showSpares(false)} />
      </section>}
      {conn.heistProblem && <p role="status" className="heistProblem">{t(catalogKey(conn.heistProblem))}</p>}
      {pending ? <div className="heistReplace" role="group" aria-label={t("Replace equipment")}>
        <span aria-live="polite">{t('Swap in')} {kitName(pending)}</span>
        {gear.map(id => <button key={id} onClick={() => chooseGear(id)}>{t('Replace')} {kitName(id)}</button>)}
        <button className="bare" onClick={() => replace(undefined)}>{t('Cancel')}</button>
      </div> : <>
        <DeckButton h={h} gains={gains} complete={!finale || (fitting && validGear(gear, h))} save={editable ? edit : undefined} />
        {preview.length ? <button className="primary routeReturn" onClick={() => trace([])}>
          <Icon name="back" />{t('Back to {name}', { name: t(catalogKey(mission.name)) })}
        </button> : <button className="primary" disabled={pendingRequest(!conn.online) || visibleLimit(!!conn.heistProblem || (fitting && !validGear(gear, h)), 'status')}
          onClick={e => advance(e.currentTarget)}>{done && picked ? <span className="keepKit" key={picked}>{action}</span> : action}<Icon name="arrow" /></button>}
      </>}
    </footer>
    {abandoning && match && !done && <AbandonHeist match={match} close={() => askAbandon(false)} />}
    {selectingKit && (lockedSignature ? <HeistDetails id={h.signature} unlock={h.signature} h={h} close={() => pickKit(false)} /> :
      <Modal label={t('Choose signature')} close={() => pickKit(false)}>
        <h2>{t('Choose signature')}</h2>
        <p>{t('Your signature starts in hand. After a raid, you can give that spot to loot instead.')}</p>
        <div className="heistRoster">{starters.map(id =>
          <HeistCard key={id} h={h} id={id} unlock={id} selected={h.signature === id}
            note={signatures.includes(id) ? undefined : t(factionNames[factionOf(runner)]) + ' ' + t('mastery')}
            select={() => changeStarter(id)} />)}</div>
      </Modal>)}
    {review && <Modal label={t('Deck changes')} close={() => nav.go('safehouse')}>
      <section className="starterPreview">
        <h2>{t('Deck changes')}</h2>
        {start?.lostLender && <strong>{t('Lender')} · {network[start.lostLender].person} → {lender ? network[lender].person : t('No loan')}</strong>}
        {!sideboard && <strong>{language.runnerName(runnerFor(h))} · {kitName(h.signature)}</strong>}
        {sideboardFor(h).map((id, i) => review[i] !== id && <p key={i}>
          {i === 0 && t('In hand') + ' · '}<del>{kitName(review[i])}</del> → {kitName(id)}
        </p>)}
        <div>
          <button onClick={() => nav.go('safehouse')}>{t('Cancel')}</button>
          <button className="primary" onClick={() => setReview(undefined)}>{t('Apply')}</button>
        </div>
      </section>
    </Modal>}
    {proposed && <Modal label={t('Deck changes')} close={() => previewStarter(undefined)}>
      <section className="starterPreview">
        <h2>{t('Deck changes')}</h2>
        <HeistCard id={proposed.signature} h={proposed} unlock={proposed.signature}
          note={language.runnerName(runnerFor(proposed)) + ' · ' + t('Starting signature')} />
        <small>{t('Replace all six')} · {t('Editable cards')}</small>
        <del>{slots(h)}</del>
        <strong>{slots(proposed)}</strong>
        <p>{t('Opening hand ·')} {kitName(proposed.signature)} + {kitName(sideboardFor(proposed)[0])}</p>
        {proposed.sites?.map(site => {
          const old = h.sites?.find(s => s.job === site.job)
          return old && old.loot !== site.loot && <p key={site.job}>{t(missionName(site))} · {t('Loot')}<br />
            {kitName(old.loot)} → {kitName(site.loot)}</p>
        })}
        <div>
          <button onClick={() => previewStarter(undefined)}>{t('Cancel')}</button>
          <button className="primary" onClick={e => {
            handoff(e.currentTarget.closest('.starterPreview')?.querySelector('.heistArt') ?? null, art(cards[proposed.signature].art), 'signature')
            setRunner(proposed.runner)
            select(proposed.signature)
            edit(undefined)
            previewStarter(undefined)
            pickKit(false)
          }}>{t('Apply')}</button>
        </div>
      </section>
    </Modal>}
    {book && (!c.attempts ? <Modal wide label={t("Heist guide")} close={() => showBook(false)}>
      <h2>{t('Heist guide')}</h2>
      <Guide learn={() => { showBook(false); nav.open('learn') }} />
    </Modal> : <CollectionBook choice={profile} collection={c} signature={currentSignature(h, h.signature)}
      migrated={!!profile.data.heist && !profile.data.heist.edition}
      runner={h.runner} choose={previous ? undefined : changeStarter} close={() => showBook(false)} />)}
  </main>
}

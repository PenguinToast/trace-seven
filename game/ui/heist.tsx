import { overdriveId, overdriveRewards, overdriveTargets } from '../heist/overdrive.ts'
import { systems } from '../heist/systems.ts'
import { ArtReward } from './heistArt.tsx'
import { winCondition } from '../outcomes.ts'
import { useLayoutEffect, useState } from 'react'
import { cards } from '../catalog.ts'
import { SiteScene } from './art/SiteScene.tsx'
import { CorpBrief, RecordBook, RivalName } from './heistOpposition.tsx'
import { FinaleIntel, iceName } from './heistIntel.tsx'
import { boardCommand } from './client.ts'
import {
  bank, recruited, supplyFor, currentSignature, ended, featuredSignature, planHeist, raid, raidCount, trainingRaid, urgentAudit, heistEdition, isPerfect, jobNames, leadFor, leadsFor, maxSecurity, nextHeist, offers,
  usesRoster, rules, signatures, souvenirs, usesEquipment, type Collection, type Heist, type Job, type Prep, type RunnerKey, type Security,
} from '../heist/model.ts'
import { alternateFor, breakerSlot, choiceGains, equipmentFor, nextUnlock, rigFor, runnerFor, validGear, validSideboard } from '../heist/kits.ts'
import { Debrief } from './heistDebrief.tsx'
import { LootDraft } from './heistDraft.tsx'
import { bossFor, archiveGuard, corpPlans, corps, planFor } from '../heist/plans.ts'
import { headquartersCredits, heistDeck, openingGrip, opensWithBoomerang, pinnedOpening, probeHost, prepCreditBonus, prepKit } from '../heist/rules.ts'
import { prepTurns, finaleTurns, timedFinale } from '../heist/timing.ts'
import { guestExpired, type Brief } from '../protocol.ts'
import type { View } from '../types.ts'
import type { SessionFrame } from './Frame.tsx'
import { InspectDeck, factions as factionNames } from './deckPicker.tsx'
import { LeadPicker, MatchupRecords, Sideboard } from './heistLoadout.tsx'
import { Glyph, Icon } from './icons.tsx'
import { CardLink, Kit, HeistCard, goals, title } from './heistCards.tsx'
import { chooseLender, contactIds, network, serverName, type Contact } from '../heist/contacts.ts'
import { responseFor, finaleBudget } from '../heist/response.ts'
import { knownDefense, reinforced } from '../heist/reinforcement.ts'
import { breakerAdvice } from '../heist/lesson.ts'
import { district, districtFor, districts, freightCredits, localLift, nextChoices } from '../heist/routes.ts'
import { CollectionBook, Guide, kitCount, totalKits } from './heistCollection.tsx'
import { Invite, Response, missionName, missionGoal } from './heistContracts.tsx'
import { Crew, Briefing, Network } from './heistRoute.tsx'
import { levels } from './heistSymbols.ts'
import { identityName, Modal, two } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'
import { RaidTrack, RaidBriefing, RaidResult } from './table/RaidBoard.tsx'
import { ObjectiveRoute } from './table/ObjectiveRoute.tsx'
import { raidRoute } from './table/objectiveProgress.ts'
import { PrepTimer } from './table/PrepTimer.tsx'
import { availableRunners, factionOf, runnerIds, signaturesFor, stockLevel } from '../heist/roster.ts'
import { RunnerRoster } from './heistRunners.tsx'
import { City } from './heistCity.tsx'
import { HeistPath, SafehouseBrief } from './heistProgress.tsx'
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
  return <Modal label="Abandon heist" close={() => { if (!busy) close() }}>
    <h2>Abandon this heist?</h2>
    <p>This discards your current loot and intel. Your Safehouse stays intact.</p>
    {error && <p role="alert">{error}</p>}
    <div className="row">
      <button disabled={busy} onClick={close}>Cancel</button>
      <button className="heistAbandonConfirm" disabled={busy} onClick={abandon}>
        {busy ? 'Abandoning…' : 'Abandon heist'}
      </button>
    </div>
  </Modal>
}

export function HeistHome({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { nav, profile, conn } = frame
  const c = profile.heist
  const [book, showBook] = useState(false)
  const [newArt, reveal] = useState(() => 'newArt' in nav.route ? nav.route.newArt : undefined)
  const [contactsOpen, showContacts] = useState(false)
  const [roster, showRoster] = useState(false)
  const runners = availableRunners(c)
  const [records, showRecords] = useState(false)
  const [abandon, askAbandon] = useState(false)
  const active = match?.heist
  const live = !!active && !match?.winner
  const completed = !!match && ended(match)
  const tier = maxSecurity(c)
  const crew = contactIds.filter(id => recruited(c, id))
  const upcoming = nextUnlock(stockLevel(c))
  const next = active && !live && !completed ? nextHeist(active, match?.winner === 'runner' ? raid(active)?.loot : undefined) : active
  const hasBrief = !!match || !c.attempts
  const attempted = active?.attempt ?? c.attempts + 1
  const caption = live ? 'Resume ' + (raid(active!) ? missionName(raid(active!)!) : jobNames[active!.job])
    : match ? heistNext(match, c) : c.attempts ? 'Plan a heist' : 'Plan first raid'
  const last = nav.games.find(m => m.heist?.attempt === c.attempts && !m.heistAbandoned && ended(m))
  const featured = active?.runner ?? (c.attempts === 1 ? 'loup' : c.attempts === 2 ? 'shaper' : last?.heist?.runner ?? 'criminal')
  const signature = active?.signature ?? featuredSignature(c)
  return <main className="safehouse">
    <header className="hideout">
      <div>
        <small><Glyph name="heist" /> Heist {two(attempted)} · {completed ? 'Debrief' : active ? 'In progress' : attempted < 3 ? 'Ready to plan' : districts[districtFor(attempted, c.citySeed)].name}</small>
        <h1>Safehouse</h1>
        {!hasBrief && <p>{c.attempts <= 2
          ? runnerFor({ edition: heistEdition, runner: featured }).title + ' joined your crew. '
          : ''}Starting kit · {title(signature)}</p>}
      </div>
      <div className="homeHeistActions">
        <button className="primary" onClick={() => live ? nav.watch(match!.id) : nav.go('heist')}>
          {caption}<Icon name="arrow" />
        </button>
        {active && !completed && <button className="bare heistAbandon" disabled={!conn.online}
          aria-haspopup="dialog" onClick={() => askAbandon(true)}>Abandon heist</button>}
      </div>
    </header>
    {hasBrief && !contactsOpen
      ? <SafehouseBrief match={match} next={next} c={c} />
      : <City c={c} attempt={attempted} plan={active ? undefined : nav.planWith} />}
    <footer className="safeTools">
      {hasBrief ? <button className="safeProgress" aria-pressed={contactsOpen} onClick={() => showContacts(!contactsOpen)}>
        <Glyph name={contactsOpen ? 'back' : 'camp'} />{contactsOpen ? 'Overview' : 'Contacts'}
      </button> : <span className="safeProgress">{crew.length}/{contactIds.length} contacts{upcoming
        ? ' · ' + stockLevel(c) + '/' + upcoming.count + ' signatures to next upgrade'
        : ' · Security ' + levels[tier - 1]}</span>}
      <button onClick={() => showRoster(true)} aria-haspopup="dialog">Runners<span> · {runners.length}/{runnerIds.length}</span> <Glyph name="arrow" /></button>
      <button onClick={() => showBook(true)} aria-haspopup="dialog">Collection <Glyph name="arrow" /></button>
      <button onClick={() => showRecords(true)} aria-haspopup="dialog">Records <Glyph name="arrow" /></button>
    </footer>
    {!!newArt?.length && <ArtReward ids={newArt} choice={profile} close={() => reveal(undefined)} />}
    {roster && <RunnerRoster c={c} current={featured} close={() => showRoster(false)} planning={!active}
      choose={active ? undefined : nav.planAs} />}
    {records && <Modal label="Heist records" close={() => showRecords(false)}>
      <small>Security {levels[tier - 1]} · {crew.length}/{contactIds.length} contacts</small>
      <h2>Heist records</h2>
      <RecordBook c={c} recent={last?.heist?.division}>
        <p>{tier !== 4 ? 'Win a finale on ' + levels[tier - 1] + ' to unlock Security ' + levels[tier] + '.' : 'Win the Security IV finale to earn Overdrive card art.'}</p>
        {last && <p>Last heist · {debrief(last)}{last.score && last.heist?.job === 'hq' ? ' · ' + last.score.runner + '–' + last.score.corp : ''}</p>}
        <MatchupRecords records={c.records} />
        {active ? <section className="nextLead">
          <h3>{completed ? debrief(match!) : 'Heist ' + two(attempted) + ' · Security ' + levels[active.security - 1]}</h3>
          <HeistPath h={next ?? active} winner={completed ? match?.winner : undefined} />
          {next && live && raid(next) && <p>{missionGoal(raid(next)!)}</p>}
          {next?.sites && (next.job === 'hq' || next.sites.some(s => s.result)) && <Network h={next} summary />}
          {!completed && next && next.job !== 'hq' && <p>{next.dossier?.plan ? corpPlans[next.dossier.plan].title : 'Breach HQ to scout the plan.'} {next.dossier?.ice ? 'Main ice · ' + next.dossier.ice : 'Breach R&D to identify the main ice.'}</p>}
        </section> : <Career c={c} />}
      </RecordBook>
    </Modal>}
    {book && <CollectionBook choice={profile} collection={c} signature={signature}
      track={active ? undefined : job => nav.planWith(signature, undefined, job)}
      choose={active ? undefined : (id, as) => as ? nav.planAs(as, id) : nav.planWith(id)}
      migrated={!!profile.data.heist && !profile.data.heist.edition} close={() => showBook(false)} />}
    {abandon && match && !completed && <AbandonHeist match={match} close={() => askAbandon(false)}
      complete={() => { askAbandon(false); nav.go('heist') }} />}
  </main>
}

function Route({ h }: { h: Heist }) {
  const route: Job[] = [h.first, h.first === 'lab' ? 'warehouse' : 'lab', 'hq']
  return <ol className="heistRoute" aria-label="Heist route">
    {route.map((job, i) => <li key={job} aria-current={i + 1 === h.stage ? 'step' : undefined}
      data-past={i + 1 < h.stage || undefined}>
      <Icon name={icons[job]} />{jobNames[job]}
    </li>)}
  </ol>
}

function commanderTitle(boss: NonNullable<ReturnType<typeof bossFor>>, response: ReturnType<typeof responseFor>) {
  const lane = boss.ready === 'remote1' && response?.triggered ? response.target : boss.ready
  return [identityName(cards[boss.identity].title), boss.scoredAgenda && '1 pt', serverName(lane) + ' ice rezzed']
    .filter(Boolean).join(' · ')
}

function Intel({ h, view, fitting }: { h: Heist; view?: View; fitting?: boolean }) {
  const earned = view?.heist
  if (earned?.scouts) h = { ...h, scouts: earned.scouts, dossier: { plan: earned.plan, ice: earned.ice } }
  const plan = planFor(h)
  const archives = archiveGuard(h)
  const ice = h.dossier?.ice
  const boss = bossFor(h)
  const response = responseFor(h, view?.heist?.scouted)
  const moved = response?.triggered && serverName(response.target)
  const security = !h.sites && fitting && h.security > 1
  const ids = [...new Set([...h.intel, ...(view?.heist?.intel ?? []), ...Object.values(h.scouts ?? {}).filter(id => id !== null)])]
  const status = (s: 'hq' | 'rd') => view?.heist?.scouted?.includes(s) ? 'Report pending' :
    h.job === 'hq' ? 'Unknown' : s === 'hq' ? 'Breach HQ' : 'Breach R&D'
  return <section className="heistIntel">
    <small>Finale intel</small>
    {h.job === 'hq' && <Response h={h} />}
    {boss && <section className="raidBoss">
      <h3>{commanderTitle(boss, response)}</h3>
      <div>
      <CardLink id={boss.identity} note="Commander" />
      {boss.scoredAgenda && <CardLink id={boss.scoredAgenda} note="Scored · 1 pt" />}
      <span>{boss.summary}</span></div>
    </section>}
    {h.corp && h.division && !boss && (!view || h.job === 'hq') && <CorpBrief id={h.division} faction={h.corp} />}
    {usesEquipment(h) && <div className="heistSignals">
      <span><small>Corp plan</small><strong>{plan?.title ?? status('hq')}</strong>
        {plan?.focus}</span>
      <span><small>Main ice</small><strong>{ice ?? status('rd')}</strong>
        {ice && <>11 of 15 · Starts on {moved || 'Server 1'}</>}</span>
    </div>}
    {h.edition && (h.security > 1 || reinforced(h, 'hq') || reinforced(h, 'rd')) && <div className="heistLinks heistGuards" aria-label="Starting ice">
      {(['hq', 'rd'] as const).map(server => {
        const name = server === 'hq' ? 'HQ' : 'R&D', id = knownDefense(h, server)
        return id ? <CardLink key={server} id={id} note={name + (moved === name ? ' inner · ' : ' · ') + cards[id].subtypes[0]} /> :
          <span key={server}>{name} · {id === null ? (moved === name ? 'Diverted guard only' : 'No ice') : view?.heist?.scouted?.includes(server) ? 'Pending' : 'Unknown'}</span>
      })}
      {archives && (archives.ice
        ? <CardLink id={archives.ice} note={'Archives · ' + cards[archives.ice].subtypes[0]} />
        : <span>Archives · Guarded</span>)}
    </div>}
    {!usesEquipment(h) && h.security === 1 && <p>No starting ice. The same ice can appear at every site.</p>}
    {(!!ids.length || plan || security) && <section>
      <h3>{[security && rules[h.rule].title, plan && 'Corp plan', !!ids.length && 'Known ice'].filter(Boolean).join(' · ')}</h3>
      {security && <SecurityRule h={h} />}
      {plan && <p>{plan.summary}</p>}
      <div className={'heistLinks' + (fitting ? ' heistIceList' : '')}>{ids.map(id => {
        const card = cards[id]
        // Printed values only. The Corp can still advance or modify the ice.
        const n = card.text.match(/\[subroutine\]/g)?.length ?? 0
        const note = fitting && card.strength != null && n
          ? card.subtypes[0] + ' · Base ' + card.strength + ' · ' + n + (n === 1 ? ' sub' : ' subs')
          : card.subtypes[0]
        return <CardLink key={id} id={id} note={note} />
      })}</div>
    </section>}
  </section>
}

function SecurityRule({ h }: { h: Heist }) {
  const sites = h.security !== 3 ? (h.edition ? 'HQ or R&D' : 'HQ')
    : archiveGuard(h) ? 'R&D and Archives'
    : h.edition === 5 && h.corp === 'jinteki' && !h.dossier?.plan ? 'R&D and one other central'
    : 'HQ and R&D'
  return h.security === 1 ? null : <p>
    <b>{rules[h.rule].title}</b> · {rules[h.rule].text}
    {' Starting ice on ' + sites + '.'}
  </p>
}

function Opening({ h }: { h: Heist }) {
  const hq = h.job === 'hq'
  const { rig, hand, credits } = hq
    ? { rig: rigFor(h), hand: openingGrip(h), credits: headquartersCredits(h) } : prepKit(h)
  return <section className="heistOpening">
    <div className="openingLabel">
      <small>Opening hand · {credits}₡</small>
      {pinnedOpening(h) && <span>+ 3 drawn · Redraw once</span>}
    </div>
    <div className="heistLinks">{hand.map((id, i) =>
      <CardLink key={i} id={id} note={pinnedOpening(h) ? i === 0 ? leadsFor(h).length > 1 ? 'Lead' : 'Signature' : 'Support' : undefined} />)}
    </div>
    {!pinnedOpening(h) && hq && <p>A mulligan reshuffles your hand.</p>}
    {!!rig.length && <><small>Installed</small>
      <div className="heistLinks">{rig.map(id => <CardLink key={id} id={id} />)}</div></>}
    {hq && hasJeitinho(h) && <p>Successful runs on all three centrals let you score Jeitinho at turn end. Three copies win.</p>}
  </section>
}

function PrepInfo({ h }: { h: Heist }) {
  const loot = offers(h)
  if (h.bonusCard && !h.bonus) loot.push(h.bonusCard)
  return <>
    <small>Pick one on success{h.edition && ' · +' + prepCreditBonus + ' finale credits'}</small>
    <div className="heistPrizes">{loot.map(id => <HeistCard key={id} id={id} preview
      note={id === h.bonusCard ? 'Bonus' : undefined} unlock={currentSignature(h, id)} />)}</div>
    <section>
      <h3>Risks &amp; rewards</h3>
      {h.job === 'warehouse' && <p>Both breaches can count on the same turn.</p>}
      {h.bonusCard && <p>Finish early and you can risk this job’s rewards. Breach Server 1 before lockdown to add the bonus card to your choices.</p>}
      <p>Miss the deadline and you move on without this job’s rewards. Flatlining or conceding ends the heist. You can still keep one new signature from earlier loot.</p>
      {usesEquipment(h) && <p>At Headquarters, choose two cards to start installed. Win the finale to unlock higher security.</p>}
      <p>You can leave and resume. During a raid, you can rewind your decisions until a reveal, a random outcome or the Corp’s next move.</p>
    </section>
  </>
}

function Mission({ h, pushing }: { h: Heist; pushing?: boolean }) {
  return <>
    <small className="heistClock"><Glyph name={h.job === 'hq' ? 'credits' : 'lock'} /> {h.job === 'hq'
      ? headquartersCredits(h) + ' starting credits' : 'Lockdown after ' + prepTurns + ' Runner turns'}</small>
    <h2 className="heistGoal"><LessonText>{pushing ? 'Breach Server 1.' : goals[h.job]}</LessonText></h2>
    {h.job === 'hq' ? <SecurityRule h={h} /> : <>
      {usesEquipment(h) && <p>Breach HQ to reveal the Corp’s plan or R&D for its main ice type.</p>}
      {h.edition === 2 && h.security >= 2 && <p>Breach HQ or R&D to reveal its starting ice in the finale.</p>}
      <PrepInfo h={h} />
    </>}
    <Opening h={h} />
  </>
}

export function HeistTracker({ heist: h, view, details }: { heist: Heist; view: View; details: () => void }) {
  if (h.sites) return <RaidTrack h={h} view={view} details={details} jeitinho={hasJeitinho(h)} />
  const { pushing, progress, ice, plan } = view.heist!
  const route = raidRoute(view)
  const title = view.winner ? jobNames[h.job] : h.job === 'hq' ? hasJeitinho(h) ? '7 points or Jeitinho' : 'Steal 7 points'
    : pushing ? 'Breach Server 1' : progress === 2 ? 'Leave or push?' : h.job === 'lab' ? 'R&D · ' + progress + '/2 turns'
    : progress ? 'Breach HQ' : 'Breach Archives'
  return <button className="objectiveTrack" aria-haspopup="dialog" onClick={details} title={goals[h.job]}>
    <span className="objectiveHead">
      <span>{h.job === 'hq' && <Glyph name="diamond" />} {jobNames[h.job]}</span>
      {h.job === 'hq' ? <span>{view.turn ? 'Turn ' + view.turn : 'Setup'}</span> : <PrepTimer view={view} />}
    </span>
    <span className="objectiveBody" aria-live="polite">
      {route ? <ObjectiveRoute stops={route} progress={progress} /> : <strong>{title}</strong>}
      {h.job !== 'hq' && (plan || ice) && <span className="checks">
        {[plan && corpPlans[plan].title, ice && 'Main ice · ' + ice].filter(Boolean).join(' · ')}
      </span>}
      {h.job === 'hq' && h.security >= 2 && <span className="checks">{rules[h.rule].title}</span>}
    </span>
  </button>
}

export function HeistObjective({ heist: h, view }: { heist: Heist; view: View }) {
  return <section className="heistObjective">
    {h.sites && view.heist ? <RaidBriefing h={h} view={view} jeitinho={hasJeitinho(h)} objective={raid(h) ? missionGoal(raid(h)!) : goals[h.job]} /> : <>
      <h3>{jobNames[h.job]} · {h.stage}/{raidCount(h) + 1}</h3>
      <Mission h={h} pushing={view.heist?.pushing} />
    </>}
    <Intel h={h} view={view} />
    <Signature h={h} />
  </section>
}

function debrief(m: Brief) {
  if (isPerfect(m)) return 'Perfect heist'
  if (m.heist?.job === 'hq') return m.winner === 'runner' ? 'Heist complete' : 'Heist failed'
  if (ended(m)) return 'Heist ended'
  return m.winner === 'runner' ? (m.heist?.bonus ? 'Bonus secured' : 'Job complete') : 'Job lost'
}

export function heistNext(m: Brief, collection?: Collection) {
  if (!collection || !m.heist || m.heistAbandoned) return 'Heist'
  if (ended(m)) return souvenirs(collection, m.heist).length ? 'Keep a card' : 'View debrief'
  if (m.heist.sites) {
    if (m.winner === 'runner' && raid(m.heist)?.trial) return 'Choose loot'
    if (m.heist.stage === raidCount(m.heist)) return 'Choose equipment'
    const choices = nextChoices(m.heist)
    return choices.length === 1 ? 'Continue to ' + missionName(choices[0]) : 'Choose next raid'
  }
  return m.winner === 'runner' ? 'Choose loot' :
    m.heist.stage === 2 && usesEquipment(m.heist) ? 'Choose equipment' : 'Next job'
}

export function HeistResult({ m }: { m: Brief }) {
  if (m.heistAbandoned) return <h1 className="milestone">Heist abandoned</h1>
  const h = m.heist!
  const site = raid(h)
  if (!ended(m) && site) {
    const won = m.winner === 'runner'
    const after = nextHeist(h, won ? site.loot : undefined)
    return <RaidResult site={after.sites!.find(s => s.job === h.job)!} heist={h} after={after} condition={winCondition(m)} />
  }
  return <>
    <h1 className="milestone">{debrief(m)}</h1>
    {winCondition(m) === 'lockdown' && timedFinale(h) && m.score && <p>
      You stole {m.score.runner} of 7 points before the end of turn {finaleTurns}.
    </p>}
    {!ended(m) && <p>{m.winner === 'runner'
      ? 'Choose one loot card.' + (h.edition ? ' You earned ' + prepCreditBonus + ' extra credits for the finale.' : '')
      : 'No loot this time. Your intel carries over.'}</p>}
  </>
}

function Signature({ h, change }: { h: Heist; change?: () => void }) {
  return <>
    <div className="heistTitle"><small>{leadFor(h) === h.signature ? 'Signature · Starts in hand' : 'Starting signature'}</small>
      {change && <button className="bare" onClick={change}>Change <Glyph name="swap" /></button>}
    </div>
    <HeistCard h={h} id={h.signature} unlock={h.edition && h.signature} />
    {!!h.loot.length && <div className="heistLinks">
      {h.loot.map(id => <CardLink key={id} id={id} note={id === leadFor(h) ? 'Lead · Starts in hand' : 'Loot'} />)}
    </div>}
    {!!h.edition && <section>
      <h3>{usesRoster(h) ? 'Signature preset' : 'Support cards'}</h3>
      <Kit h={h} id={h.focus ?? h.signature} />
      <CardLink id={runnerFor(h).identity} note="Runner" />
    </section>}
  </>
}

function Refit({ h, choose }: { h: Heist; choose: (id: string) => void }) {
  const active = h.focus ?? h.signature
  return <section>
    <h3>Refit · {title(active)}</h3>
    <div className="heistLinks" role="group" aria-label="Support kit">
      {[h.signature, ...h.loot].map(id => <button key={id} onClick={() => choose(id)}
        aria-pressed={active === id}>{title(id)}</button>)}
    </div>
    <Kit h={h} id={active} />
  </section>
}

function Equipment({ h, pending, choose, intel }: { h: Heist; pending?: string; choose: (id: string) => void; intel: () => void }) {
  const gear = h.gear!
  const rig = rigFor(h)
  const options = equipmentFor(h)
  const tools = options.filter(id => !breakerSlot(h, id))
  const intelClass = h.dossier?.ice
  const pick = (id: string) => <HeistCard key={id} id={id} selected={gear.includes(id)} pending={pending === id} select={() => choose(id)} />
  const used = rig.reduce((total, id) => total + (cards[id].memory ?? 0), 0)
  return <section>
    <div className="heistTitle">
      <h2>Install two cards for free</h2>
      <strong aria-live="polite"><Glyph name="memory" /> {4 - used} MU free</strong>
    </div>
    <p className="gearRule">Two different breaker types, or one breaker and a tool.</p>
    {h.sites && <button className="bare mobileGearIntel" aria-haspopup="dialog" onClick={intel}>
      {intelClass ? iceName(intelClass) + ' · 11 of 15' : 'Main ice unknown'} · Finale intel <Glyph name="arrow" />
    </button>}
    {probeHost(h) && <p>Ghost Probe · Patched onto {title(probeHost(h)!)} while installed.</p>}
    {rig.includes('coalescence') && <CardLink id="coalescence" note="Already installed · 2 counters" />}
    <div className="heistGear" role="group" aria-label="Equipment">
      {(['barrier', 'code gate', 'sentry'] as const).map(ice => {
        const { id, against } = breakerAdvice(h, ice)
        const alt = alternateFor(h, id)
        const label = 'Break ' + against
        return <div className="heistLane" key={ice} role="group" aria-label={label}>
          <small>{label}</small>
          {pick(id)}{alt && pick(alt)}
        </div>
      })}
      <div className="heistLane gearTools" role="group" aria-label="Tools">
        <small>{tools.length > 1 ? 'Tools' : 'Tool'}</small>
        {tools.map(pick)}
      </div>
    </div>
    <div className="heistLinks gearFallbacks"><small>{opensWithBoomerang(h) ? 'Boomerang starts in hand' : 'Also in your deck'}</small>
      {Object.entries(runnerFor(h).fallbacks).map(([id, n]) => <CardLink key={id} id={id} note={n + '×'} />)}
    </div>
    {!h.sites && <Opening h={h} />}
  </section>
}

function Career({ c }: { c: Collection }) {
  const full = c.unlocked.length === signatures.length
  return <section className="masterMarks">
    <span><b>{c.attempts}</b> Heists</span>
    <span><b>{availableRunners(c).length}/{runnerIds.length}</b> Runners</span>
    <span><b>{kitCount(c)}/{totalKits}</b> Signatures</span>
    {full && <>
      <span><b>{Object.values(c.records ?? {}).filter(n => n === 4).length}/{runnerIds.length * Object.keys(corps).length}</b> Matchups · IV</span>
      <span><b>{Object.values(c.clears).filter(level => level === 4).length}/{totalKits}</b> Signatures · IV</span>
      <span><b>{c.perfect.length}/{totalKits}</b> Perfect</span>
      <span><b>{Object.values(c.favors ?? {}).filter(n => n === 4).length}/{contactIds.length}</b> Contacts · IV</span>
    </>}
  </section>
}

export function HeistScreen({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { profile, nav, conn } = frame
  const c = profile.heist
  const [signature, select] = useState(() => {
    const requested = 'signature' in nav.route && nav.route.signature
    return requested || featuredSignature(c)
  })
  const last = nav.games.find(m => m.heist?.attempt === c.attempts)?.heist
  const [runnerPick, setRunner] = useState<RunnerKey | undefined>('runner' in nav.route ? nav.route.runner : undefined)
  // On reload the collection can arrive before the lobby's match list.
  const requestedRunner = runnerPick ?? last?.runner ?? 'criminal'
  const runner = availableRunners(c).includes(requestedRunner) ? requestedRunner : 'criminal'
  const starters = signaturesFor(c, runner)
  const [sideboard, edit] = useState<string[]>()
  const [security, level] = useState(maxSecurity(c))
  const [destination, choose] = useState<Prep | undefined>(() => 'destination' in nav.route ? nav.route.destination : undefined)
  const [selectedContact, invite] = useState<Contact | undefined>(() => 'invitation' in nav.route ? nav.route.invitation : undefined)
  const [sponsor, setSponsor] = useState<Contact | undefined>(() => 'sponsor' in nav.route ? nav.route.sponsor : undefined)
  const contact = selectedContact && recruited(c, selectedContact) ? selectedContact : undefined
  const lender = chooseLender(c, contact, sponsor)
  const [loan, borrow] = useState<string>()
  const [reward, pick] = useState<string>()
  const [focus, refit] = useState<string>()
  const [lead, setLead] = useState<string>()
  const [book, showBook] = useState(false)
  const [abandoning, askAbandon] = useState(false)
  const [gear, equip] = useState<string[]>([])
  const [selectingKit, pickKit] = useState(false)
  const [pending, replace] = useState<string>()
  const [preparing, prepare] = useState(false)
  const [scouting, showIntel] = useState(false)
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [preparing])

  const previous = match?.heist
  const done = !!match && ended(match)
  const resume = !!match && !match.winner
  const options = !previous ? [] : done ? souvenirs(c, previous) :
    match.winner === 'runner' ? offers(previous) : []
  const draft = previous && !done && options.length === 2 && raid(previous)?.trial
  const unlockFor = (id: string) => previous && !done ? currentSignature(previous, id) : id
  const picked = reward && options.includes(reward) ? reward : draft ? options[0] : previous?.bonus && !done ? options.at(-1) :
    options.find(id => !c.unlocked.includes(unlockFor(id))) ?? options[0]

  const next = !previous ? { ...planHeist(starters.includes(signature) ? signature : featuredSignature(c),
    Math.min(security, maxSecurity(c)) as Security, c, destination, contact), ...supplyFor(c), ...(lender && { lender }), runner, corp: undefined }
    : done || resume ? previous : nextHeist(previous, picked, focus, destination)
  const finale = !done && !resume && usesEquipment(next) && next.job === 'hq'
  const fitting = finale && (!!next.sites || preparing || !picked)
  const editable = usesRoster(next) && !done && !resume
  const usable = editable && validSideboard(sideboard, next)
  const canLead = editable && leadsFor(next).length > 1
  const h = {
    ...next, ...(finale && { gear }), ...(usable && { sideboard }),
    ...(canLead && lead && leadsFor(next).includes(lead) && { lead }),
    ...(!pinnedOpening(next) && editable && next.job === 'relay' && loan && runnerFor(next).breakers.includes(loan) && { gear: [loan] }),
  }
  const isTool = (id: string) => !breakerSlot(h, id)
  const gains = editable && previous ? choiceGains(previous, h) : []
  const canRefit = !!previous && !done && !resume && h.edition === 2 && h.loot.length > 0
  const banked = done ? bank(c, match, picked) : c
  const action = done ? picked ? 'Keep ' + title(picked) : 'Return to Safehouse' :
    finale && !fitting ? 'Choose equipment' :
    !resume && urgentAudit(h, raid(h)) ? 'Enter urgent Audit' :
    (resume ? 'Resume ' : 'Enter ') + (raid(h) ? missionName(raid(h)!) : jobNames[h.job]) +
      (!resume && timedFinale(h) ? ' · ' + finaleTurns + ' turns' : '')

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
  function advance() {
    if (done) {
      const awards = banked === c ? [] : overdriveRewards(match).filter(id => !profile.cardStyles.unlocked.includes(id))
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
    choosing ? 'Choose one loot card' : h.sites && !resume && h.job !== 'hq' ? routeTitle : jobNames[h.job]
  const choices = choosing && <div className="heistChoices" role="group" aria-label="Loot">
    {options.map(id => {
      const kit = unlockFor(id)
      const note = (id === previous?.bonusCard ? 'Bonus · ' : '') + (c.unlocked.includes(kit) ? 'Owned' : 'New')
      return <HeistCard key={id} id={id} selected={id === picked} select={() => chooseLoot(id)}
        note={note} h={h} unlock={kit} />
    })}
  </div>

  const liveRaid = h.sites && !done && h.job !== 'hq'
  const boss = fitting && bossFor(h)
  const prints = fitting ? overdriveTargets(h).filter(id => !profile.cardStyles.unlocked.includes(overdriveId(id))) : []

  const introduction = liveRaid && trainingRaid(h) && !resume
  return <main className="heistSheet" data-raid={h.sites ? h.job : undefined} data-intro={introduction || undefined}>
    <header>
      {h.sites && (done || fitting) && <SiteScene job={done ? 'homecoming' : 'headquarters'} />}
      <div>{!introduction && <small>{h.corp && <><RivalName h={h} faction={h.corp} /> · </>}Heist {two(h.attempt)} · Security {levels[h.security - 1]}</small>}
        <h1>{heading}</h1>
        {introduction && <p>Three raids for loot. Then race to 7 agenda points.</p>}
      </div>
      <button aria-haspopup="dialog" onClick={() => showBook(true)}
        aria-label={!c.attempts ? 'Heist guide' : 'Collection · Signatures ' + kitCount(c) + '/' + totalKits}>
        {!c.attempts ? <><Glyph name="guide" /> Guide</> :
          <><Glyph name="deck" /> <span>Collection</span> {kitCount(c)}/{totalKits}</>}
      </button>
      <div className="heistRunInfo">
        {!h.sites ? <Route h={choosing && previous ? previous : h} /> :
          <HeistPath h={h} winner={done ? match?.winner : undefined} />}
        {draft ? <LootDraft key={match!.id} before={previous!} options={options} picked={picked!} choose={chooseLoot}
          owned={c.unlocked.includes(options[0])} /> :
          previous && h.sites && <span className="raidByline">{runnerFor(h).title} · {title(h.signature)}</span>}
        {match && !done && <button className="bare heistAbandon" aria-haspopup="dialog"
          disabled={!conn.online} onClick={() => askAbandon(true)}>Abandon heist</button>}
      </div>
    </header>

    {!previous && <Crew h={h} c={c} runner={id => {
      setRunner(id)
      if (!signaturesFor(c, id).includes(signature)) select(featuredSignature(c))
      edit(undefined)
    }} signature={() => pickKit(true)} level={level} />}
    {liveRaid ? <Briefing h={h} collection={c} target={!previous ? destination : undefined} choose={resume ? undefined : choose} borrow={resume || pinnedOpening(h) ? undefined : borrow}
      invite={!previous && <Invite c={c} contact={contact} lender={lender} setLender={setSponsor}
        set={id => { invite(id); choose(id ? network[id].job : undefined) }} />}
      intel={<Intel h={h} />} opening={<Opening h={h} />} /> : <div className="heistGrid" data-fitting={fitting || undefined} data-debrief={done || undefined}>
      {done ? <Debrief match={match} games={nav.games} before={c} after={banked}
        options={options} picked={picked} choose={chooseLoot} /> : fitting ? <>
        <Equipment h={h} pending={pending} choose={chooseGear} intel={() => showIntel(true)} />
        <aside>
          <div className="heistTitle">
            <strong>You {headquartersCredits(h)}₡{localLift(h) && ' (lift +' + freightCredits + ')'} · Corp {finaleBudget(h)}₡ · {timedFinale(h) ? '7 points by turn ' + finaleTurns : 'Play to 7'}</strong>
            {picked && !h.sites && <button className="bare" onClick={() => { replace(undefined); prepare(false) }}>
              <Glyph name="back" />Change loot
            </button>}
          </div>
          {h.sites ? <>
            <FinaleIntel h={h} open={() => showIntel(true)} />
            {boss && <p className="gearCommander">{commanderTitle(boss, responseFor(h))}</p>}
            <Response h={h} />
            <Network h={h} compact />
            {scouting && <Modal label="Finale intel" close={() => showIntel(false)}>
              <Intel h={h} fitting />
              <Opening h={h} />
            </Modal>}
          </> : <Intel h={h} fitting />}
          {!!prints.length && <p><b>Win to unlock Overdrive</b> · {prints.map(id => systems[id].name).join(', ')}</p>}
          {h.security >= 3 && h.caches === raidCount(h) && <p><b>Win here for a Perfect heist.</b></p>}
        </aside>
      </> : choosing ? <>
        <section>
          <small>{debrief(match!)}{h.edition && ' · +' + prepCreditBonus + ' finale credits'}</small>
          <p>{canRefit ? 'Add one card. You can change your support kit.' : 'Your pick starts in hand next job.'}</p>
          {choices}
          {editable && <small>{title(picked!)} adds two options to your sideboard</small>}
          {canRefit && <Refit h={h} choose={refit} />}
          <section>
            <h3>Deck changes</h3>
            <p>Two copies replace {previous?.loot.length ? 'Verbal Plasticity' : 'Side Hustle'}.
              {picked === 'jeitinho' && ' A third Jeitinho replaces one Daily Casts.'}
              {usesEquipment(h) && h.edition !== 5 && ' Your signature and its support cards stay in the deck.'}</p>
          </section>
        </section>
        <aside>
          <small>Next · {jobNames[h.job]}</small>
          <h3>{goals[h.job]}</h3>
          {h.job !== 'hq' && <p>{prepTurns} Runner turns before lockdown.</p>}
          <Intel h={h} />
          {!finale && <Mission h={h} />}
        </aside>
      </> : <>
        <section>
          {h.sites ? <><h2>{goals.hq}</h2><Network h={h} /><Opening h={h} /></> : <Mission h={h} />}
          {canRefit && <Refit h={h} choose={refit} />}
        </section>
        <aside>
          <Signature h={h} />
          <Intel h={h} />
        </aside>
      </>}
    </div>}

    <footer className="heistActions" data-leads={canLead && !pending || undefined}>
      {canLead && !pending && <LeadPicker h={h} choose={setLead} fresh={!!previous && h.loot.length > previous.loot.length} />}
      {editable && !pending && <Sideboard h={h} gains={gains} goal={raid(h) ? missionGoal(raid(h)!) : goals[h.job]} reset={!!sideboard && !usable} save={edit} />}
      {conn.heistProblem && <p role="status" className="heistProblem">{conn.heistProblem}</p>}
      {pending ? <div className="heistReplace" role="group" aria-label="Replace equipment">
        <span aria-live="polite">Swap in {title(pending)}</span>
        {gear.map(id => <button key={id} onClick={() => chooseGear(id)}>Replace {title(id)}</button>)}
        <button className="bare" onClick={() => replace(undefined)}>Cancel</button>
      </div> : <>
        {finale && (!fitting || !validGear(gear, h)) ?
          <span aria-live="polite">{!fitting ? title(picked!) :
            gear.some(isTool) ? 'Pick a breaker' : gear.length ? 'Pick one more' : 'Pick two cards'}</span> :
          <InspectDeck id="heist" deck={heistDeck(h)} />}
        <button className="primary" disabled={!conn.online || !!conn.heistProblem || (fitting && !validGear(gear, h))}
          onClick={advance}>{action}<Icon name="arrow" /></button>
      </>}
    </footer>
    {abandoning && match && !done && <AbandonHeist match={match} close={() => askAbandon(false)} />}
    {selectingKit && <Modal label={starters.length > 1 ? 'Choose signature' : 'Your signature'} close={() => pickKit(false)}>
      <h2>{starters.length > 1 ? 'Choose signature' : 'Your signature'}</h2>
      <p>Your signature starts in hand. After a raid, you can give that spot to loot instead.</p>
      <div className="heistRoster">{starters.map(id =>
        <HeistCard key={id} h={h} id={id} unlock={id} selected={h.signature === id}
          note={signatures.includes(id) ? undefined : factionNames[factionOf(runner)] + ' mastery'}
          select={starters.length > 1 ? () => { select(id); edit(undefined); pickKit(false) } : undefined} />)}</div>
    </Modal>}
    {book && (!c.attempts ? <Modal wide label="Heist guide" close={() => showBook(false)}>
      <h2>Heist guide</h2>
      <Guide learn={() => { showBook(false); nav.open('learn') }} />
    </Modal> : <CollectionBook choice={profile} collection={c} signature={currentSignature(h, h.signature)}
      migrated={!!profile.data.heist && !profile.data.heist.edition}
      runner={h.runner} choose={previous ? undefined : (id, as) => {
        if (as) setRunner(as)
        select(id)
        edit(undefined)
      }} close={() => showBook(false)} />)}
  </main>
}

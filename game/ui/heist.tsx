import { useLayoutEffect, useState } from 'react'
import { iceAdvice } from './heistIntel.tsx'
import { cards } from '../catalog.ts'
import { boardCommand } from './client.ts'
import {
  bank, recruited, supplyFor, contacts, currentSignature, ended, featuredSignature, planHeist, raid, trainingRaid, urgentAudit, heistEdition, isPerfect, jobNames, maxSecurity, nextHeist, offers,
  usesRoster, rules, signatures, souvenirs, starterSignature, usesEquipment, type Collection, type Heist, type Job, type Prep, type RunnerKey, type Security,
} from '../heist/model.ts'
import { alternateFor, breakerSlot, choiceGains, equipmentFor, nextUnlock, pinOnly, rigFor, runnerFor, validGear, validSideboard } from '../heist/kits.ts'
import { bossFor, archiveGuard, corpPlans, corps, planFor } from '../heist/plans.ts'
import { headquartersCredits, heistDeck, openingGrip, opensWithBoomerang, pinnedOpening, probeHost, prepCreditBonus, prepKit } from '../heist/rules.ts'
import { prepTurns, finaleTurns, timedFinale } from '../heist/timing.ts'
import { guestExpired, type Brief } from '../protocol.ts'
import type { View } from '../types.ts'
import type { SessionFrame } from './Frame.tsx'
import { InspectDeck } from './deckPicker.tsx'
import { MatchupRecords, Sideboard } from './heistLoadout.tsx'
import { Glyph, Icon } from './icons.tsx'
import { CardLink, Kit, HeistCard, goals, title } from './heistCards.tsx'
import { chooseLender, contactIds, network, serverName, type Contact } from '../heist/contacts.ts'
import { responseFor, finaleBudget } from '../heist/response.ts'
import { knownDefense, reinforced } from '../heist/reinforcement.ts'
import { missingBreaker, nextLesson } from '../heist/lesson.ts'
import { ContactStatus, Invite, NewFavors, Response, missionName, missionGoal } from './heistContracts.tsx'
import { Crew, Briefing, Network } from './heistRoute.tsx'
import { levels } from './heistSymbols.ts'
import { identityName, Modal, two } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'
import { RaidTrack, RaidBriefing, RaidResult } from './table/RaidBoard.tsx'
import { PrepTimer } from './table/PrepTimer.tsx'
import { City } from './heistCity.tsx'
import './heist.css'
import './safehouse.css'

const icons = { warehouse: 'archives', lab: 'rd', relay: 'rd', evidence: 'archives', hq: 'hq' } as const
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
    <p>You’ll lose this heist’s loot and intel. Your Safehouse stays intact.</p>
    <p>Return to planning and retry heist {two(match.heist!.attempt)} with a fresh deal.</p>
    {error && <p role="alert">{error}</p>}
    <div className="row">
      <button disabled={busy} onClick={close}>Cancel</button>
      <button className="heistAbandonConfirm" disabled={busy} onClick={abandon}>
        {busy ? 'Abandoning…' : 'Abandon heist'}
      </button>
    </div>
  </Modal>
}

function CollectionBook({ collection, signature, choose, migrated, close }: {
  collection: Collection; signature: string; choose?: (id: string) => void; migrated: boolean; close: () => void
}) {
  const { unlocked, clears } = collection
  return <Modal wide close={close} label="Collection">
    <small>{unlocked.length}/{signatures.length} signatures · {Object.keys(collection.favors ?? {}).length}/{contactIds.length} loans
      {maxSecurity(collection) === 4 && <> · {unlocked.filter(id => clears[id] === 4).length}/{signatures.length} cleared IV</>}
    </small>
    <h2>Collection</h2>
    <p>Keep one new loot card at debrief to unlock its kit. {choose ? 'Choose an unlocked signature to plan with it. Use the info button to inspect its kit.' : 'Inspect a signature to see its kit.'}</p>
    {migrated && <p>Your unlocks and records carry over to these kits.</p>}
    <p>Invite one contact before your first raid. Earn the bonus to borrow their card. Do it with a second Runner to open an outpost and borrow on any route.</p>
    {contactIds.map(contact => {
      const name = network[contact].name
      const ids = signatures.filter(id => contacts[id] === name)
      return <section className="contactCards" key={name}>
        <h3><Glyph name={recruited(collection, contact) ? 'account' : 'lock'} /> {name}</h3>
        <ContactStatus id={contact} c={collection} />
        {ids.map(id => {
          const owned = unlocked.includes(id), clear = clears[id]
          return <HeistCard key={id} id={id} unlock={id} selected={id === signature}
            note={clear ? 'Cleared ' + levels[clear - 1] + (collection.perfect.includes(id) ? ' · Perfect heist' : '') :
              owned ? 'Available' : 'Locked'}
            select={choose && owned ? () => { choose(id); close() } : undefined} />
        })}
      </section>
    })}
  </Modal>
}

export function HeistHome({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { nav, profile, conn } = frame
  const c = profile.heist
  const [book, showBook] = useState(false)
  const [records, showRecords] = useState(false)
  const [abandon, askAbandon] = useState(false)
  const active = match?.heist
  const live = !!active && !match?.winner
  const completed = !!match && ended(match)
  const tier = maxSecurity(c)
  const unlocked = c.unlocked.length
  const crew = contactIds.filter(id => recruited(c, id))
  const upcoming = nextUnlock(unlocked)
  const next = active && !live && !completed ? nextHeist(active, match?.winner === 'runner' ? raid(active)?.loot : undefined) : active
  const stage = next?.stage ?? 1
  const attempted = active?.attempt ?? c.attempts + 1
  const caption = live ? 'Resume ' + (raid(active!) ? missionName(raid(active!)!) : jobNames[active!.job])
    : match ? heistNext(match, c) : 'Plan a heist'
  const last = nav.games.find(m => m.heist?.attempt === c.attempts && !m.heistAbandoned && ended(m))
  return <main className="safehouse">
    <header className="hideout">
      <div>
        <small><Glyph name="heist" /> Heist {two(attempted)} · {completed ? 'Debrief' : active ? 'In progress' : 'Ready to plan'}</small>
        <h1>Safehouse</h1>
        <p>{active ? runnerFor(active).title + ' · ' + title(active.signature) +
          (active.corp ? ' vs ' + corps[active.corp].name : '') : !c.attempts ? 'Pick your opening card. Raid two sites, then race the Corp to 7 points.'
          : upcoming ? 'At ' + upcoming.count + ' signatures · ' + upcoming.reward
          : 'Raid two sites, then face the Corp in a race to 7 points.'}</p>
      </div>
      <div className="homeHeistActions">
        <button className="primary" onClick={() => live ? nav.watch(match!.id) : nav.go('heist')}>
          {caption}<Icon name="arrow" />
        </button>
        {active && !completed && <button className="bare heistAbandon" disabled={!conn.online}
          aria-haspopup="dialog" onClick={() => askAbandon(true)}>Abandon heist</button>}
      </div>
    </header>
    <City c={c} plan={active ? undefined : nav.planWith} />
    <footer className="safeTools">
      <span className="safeProgress">{crew.length}/{contactIds.length} contacts · Security {levels[tier - 1]}</span>
      <button onClick={() => showBook(true)} aria-haspopup="dialog">Collection · {unlocked}/{signatures.length} <Glyph name="arrow" /></button>
      <button onClick={() => showRecords(true)} aria-haspopup="dialog">Records <Glyph name="arrow" /></button>
    </footer>
    {records && <Modal label="Heist records" close={() => showRecords(false)}>
      <small>Security {levels[tier - 1]} · {crew.length}/{contactIds.length} contacts</small>
      <h2>Heist records</h2>
      <p>{tier !== 4 ? 'Win a finale on ' + levels[tier - 1] + ' to unlock Security ' + levels[tier] + '.' : 'All security levels available.'}</p>
      {last && <p>Last heist · {debrief(last)}{last.score && last.heist?.job === 'hq' ? ' · ' + last.score.runner + '–' + last.score.corp : ''}</p>}
      <MatchupRecords records={c.records} />
      {active ? <section className="nextLead">
        <h3>{completed ? debrief(match!) : 'Heist ' + two(attempted) + ' · Security ' + levels[active.security - 1]}</h3>
        <HeistPath stage={stage} done={completed} />
        {next && live && raid(next) && <p>{missionGoal(raid(next)!)}</p>}
        {next?.sites && (next.job === 'hq' || next.sites.some(s => s.result)) && <Network h={next} summary />}
        {!completed && next && next.job !== 'hq' && <p>{next.dossier?.plan ? corpPlans[next.dossier.plan].title : 'Breach HQ to scout the plan.'} {next.dossier?.ice ? 'Main ice · ' + next.dossier.ice : 'Breach R&D to identify the main ice.'}</p>}
      </section> : <NextLead c={c} />}
    </Modal>}
    {book && <CollectionBook collection={c} signature={featuredSignature(c)} choose={active ? undefined : nav.planWith}
      migrated={!!profile.data.heist && !profile.data.heist.edition} close={() => showBook(false)} />}
    {abandon && match && !completed && <AbandonHeist match={match} close={() => askAbandon(false)}
      complete={() => { askAbandon(false); nav.go('heist') }} />}
  </main>
}

function HeistPath({ stage, done }: { stage: number; done?: boolean }) {
  return <ol className="heistPath" aria-label="Heist route">
    {['First raid', 'Last raid', 'Finale'].map((label, i) => <li key={label}
      aria-current={!done && stage === i + 1 ? 'step' : undefined} data-past={stage > i + 1 || (done && stage === i + 1) || undefined}>
      <span>{stage > i + 1 || (done && stage === i + 1) ? <Glyph name="check" /> : i + 1}</span>{label}
    </li>)}
  </ol>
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

function Intel({ h, view, fitting }: { h: Heist; view?: View; fitting?: boolean }) {
  const earned = view?.heist
  if (earned?.scouts) h = { ...h, scouts: earned.scouts, dossier: { plan: earned.plan, ice: earned.ice } }
  const plan = planFor(h)
  const archives = archiveGuard(h)
  const ice = h.dossier?.ice
  const boss = bossFor(h)
  const response = responseFor(h, view?.heist?.scouted)
  const moved = response?.triggered && serverName(response.target)
  const rezzed = boss?.ready === 'rd' ? 'R&D' : moved || 'Server 1'
  const security = !h.sites && fitting && h.security > 1
  const ids = [...new Set([...h.intel, ...(view?.heist?.intel ?? []), ...Object.values(h.scouts ?? {}).filter(id => id !== null)])]
  const status = (s: 'hq' | 'rd') => view?.heist?.scouted?.includes(s) ? 'Report pending' :
    h.job === 'hq' ? 'Unknown' : s === 'hq' ? 'Breach HQ' : 'Breach R&D'
  return <section className="heistIntel">
    <small>Finale intel</small>
    {h.job === 'hq' && <Response h={h} />}
    {boss && <section className="raidBoss">
      <h3>{identityName(cards[boss.identity].title)} · 1 pt · {rezzed} ice rezzed</h3>
      <div>
      <CardLink id={boss.identity} note="Commander" />
      <CardLink id="superconducting_hub" note="Scored · 1 pt" />
      <span>{boss.summary}</span></div>
    </section>}
    {usesEquipment(h) && <div className="heistSignals">
      <span><small>Corp plan</small><strong>{plan?.title ?? status('hq')}</strong>
        {plan?.counterplay}</span>
      <span><small>Main ice</small><strong>{ice ?? status('rd')}</strong>
        {ice ? <>11 of 15 · Equip {iceAdvice(h, ice).options}<br />Starts on {moved || 'Server 1'}</>
          : 'Learn which breaker to equip.'}</span>
    </div>}
    {h.edition && (h.security > 1 || reinforced(h, 'hq') || reinforced(h, 'rd')) && <div className="heistLinks heistGuards" aria-label="Starting ice">
      {(['hq', 'rd'] as const).map(server => {
        const name = server === 'hq' ? 'HQ' : 'R&D', id = knownDefense(h, server)
        return id ? <CardLink key={server} id={id} note={name + ' · ' + cards[id].subtypes[0]} /> :
          <span key={server}>{name} · {id === null ? (moved === name ? 'Diverted guard only' : 'No ice') : view?.heist?.scouted?.includes(server) ? 'Pending' : 'Unknown'}</span>
      })}
      {archives && (archives.ice
        ? <CardLink id={archives.ice} note={'Archives · ' + cards[archives.ice].subtypes[0]} />
        : <span>Archives · Guarded</span>)}
    </div>}
    {!usesEquipment(h) && h.security === 1 && <p>No starting ice. The same ice can appear at every site.</p>}
    {(!!ids.length || plan || security) && <section>
      <h3>{[security && rules[h.rule].title, plan && 'Counterplay', !!ids.length && 'Known ice'].filter(Boolean).join(' · ')}</h3>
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
      <CardLink key={i} id={id} note={pinnedOpening(h) ? i === 0 ? 'Signature' : 'Pin' : undefined} />)}
    </div>
    {!pinnedOpening(h) && hq && <p>A mulligan reshuffles your hand.</p>}
    {!!rig.length && <><small>Installed</small>
      <div className="heistLinks">{rig.map(id => <CardLink key={id} id={id} />)}</div></>}
    {hasJeitinho(h) && <p>Run HQ, R&D and Archives successfully in one turn to score your installed Jeitinho at turn end. Score three copies on three different turns to win.</p>}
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
      <p>You can leave and resume. Rewind is off.</p>
    </section>
  </>
}

function firstTip(h: Heist) {
  const warehouse = h.job === 'warehouse'
  const id = runnerFor(h).breakers[warehouse ? 2 : 1]
  if (pinnedOpening(h)) return warehouse
    ? (h.edition ?? 0) >= 15 ? 'Archives has a sentry. Check HQ’s ice class before you mulligan.' :
      'Watch for sentries at Archives. A fracter or Mutual Favor can get you through HQ.'
    : 'Look for a decoder or Mutual Favor to get through R&D.'
  if (warehouse && id === 'orca' && (h.edition ?? 0) >= 13)
    return 'Orca costs 10₡. Protect your grip against Jinteki, or test Archives before committing to an install.'
  const action = prepKit(h).rig.includes(id) ? 'Use ' : 'Install '
  return action + title(id) + ' to break ' + (warehouse ? 'sentries.' : 'code gates.')
}

function Mission({ h, pushing }: { h: Heist; pushing?: boolean }) {
  return <>
    <small className="heistClock"><Glyph name={h.job === 'hq' ? 'credits' : 'lock'} /> {h.job === 'hq'
      ? headquartersCredits(h) + ' starting credits' : 'Lockdown after ' + prepTurns + ' Runner turns'}</small>
    <h2 className="heistGoal"><LessonText>{pushing ? 'Breach Server 1.' : goals[h.job]}</LessonText></h2>
    {h.job === 'hq' ? <SecurityRule h={h} /> : <>
      {h.attempt === 1 && <p>{firstTip(h)}</p>}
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
  const title = view.winner ? jobNames[h.job] : h.job === 'hq' ? hasJeitinho(h) ? '7 points or Jeitinho' : 'Steal 7 points'
    : pushing ? 'Breach Server 1' : progress === 2 ? 'Leave or push?' : h.job === 'lab' ? 'R&D · ' + progress + '/2 turns'
    : progress ? 'Breach HQ' : 'Breach Archives'
  return <button className="objectiveTrack" aria-haspopup="dialog" onClick={details} title={goals[h.job]}>
    <span className="objectiveHead">
      <span>{h.job === 'hq' && <Glyph name="diamond" />} {jobNames[h.job]}</span>
      {h.job === 'hq' ? <span>{view.turn ? 'Turn ' + view.turn : 'Setup'}</span> : <PrepTimer view={view} />}
    </span>
    <span className="objectiveBody" aria-live="polite"><strong>{title}</strong>
      {h.job !== 'hq' && (plan || ice) && <span className="checks">
        {[plan && corpPlans[plan].title, ice && 'Main ice · ' + ice].filter(Boolean).join(' · ')}
      </span>}
      {h.job === 'hq' && h.security >= 2 && <span className="checks">{rules[h.rule].title}</span>}
    </span>
  </button>
}

export function HeistObjective({ heist: h, view }: { heist: Heist; view: View }) {
  return <section className="heistObjective">
    {h.sites && view.heist ? <RaidBriefing h={h} view={view} jeitinho={hasJeitinho(h)} objective={raid(h) ? missionGoal(raid(h)!) : goals[h.job]}
      tip={h.attempt === 1 && (h.job === 'warehouse' || h.job === 'lab') ? firstTip(h) : undefined} /> : <>
      <h3>{jobNames[h.job]} · {h.stage}/3</h3>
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

function HeistRecord({ m, games }: { m: Brief; games: Brief[] }) {
  const h = m.heist!, { heistReveal, score } = m
  const plan = heistReveal && planFor({ ...h, dossier: heistReveal })
  const prior = games.filter(g => !g.heistAbandoned && g.winner && g.score && g.heist?.job === 'hq' && g.heist.attempt < h.attempt &&
    g.heist.security === h.security && g.heist.runner === h.runner && g.heist.corp === h.corp)
    .sort((a, b) => b.heist!.attempt - a.heist!.attempt)[0]
  const missed = [!h.dossier?.plan && 'HQ', !h.dossier?.ice && 'R&D'].filter(Boolean).join(' and ')
  return <>
    <small>Heist record</small>
    <h3>{m.winner === 'runner' ? 'Cleared security ' + levels[h.security - 1] : m.reason}</h3>
    {score && h.job === 'hq'
      ? <p>Runner {score.runner} · Corp {score.corp} · Turn {score.turn}</p>
      : <p>{jobNames[h.job]}{score && ' · Turn ' + score.turn}</p>}
    {prior && h.job === 'hq' && score && <p>Last finale in this matchup · You {prior.score!.runner} / Corp {prior.score!.corp} · Turn {prior.score!.turn}</p>}
    {plan && heistReveal && <section>
      <h3>{plan.title} · {heistReveal.ice} ice</h3>
      <p>{plan.summary}</p>
      {missed && <p>You missed the {missed} intel. Breach {missed} during a raid to see it before choosing equipment.</p>}
      <small>Your starting equipment</small>
      <div className="heistLinks">{h.gear?.map(id => <CardLink key={id} id={id} />)}</div>
    </section>}
  </>
}

export function heistNext(m: Brief, collection?: Collection) {
  if (!collection || !m.heist || m.heistAbandoned) return 'Heist'
  if (ended(m)) return souvenirs(collection, m.heist).length ? 'Keep a signature' : 'Finish heist'
  if (m.heist.sites) return m.heist.stage === 1 ? 'Choose next raid' : 'Choose equipment'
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
    return <RaidResult site={after.sites!.find(s => s.job === h.job)!} heist={h} after={after} reason={m.reason} />
  }
  return <>
    <h1 className="milestone">{debrief(m)}</h1>
    {m.reason === 'Lockdown' && timedFinale(h) && m.score && <p>
      You stole {m.score.runner} of 7 points before the end of turn {finaleTurns}.
    </p>}
    {!ended(m) && <p>{m.winner === 'runner'
      ? 'Choose one loot card.' + (h.edition ? ' You earned ' + prepCreditBonus + ' extra credits for the finale.' : '')
      : 'No loot this time. Your intel carries over.'}</p>}
  </>
}

function Signature({ h, change }: { h: Heist; change?: () => void }) {
  return <>
    <div className="heistTitle"><small>Signature · Starts in hand</small>
      {change && <button className="bare" onClick={change}>Change <Glyph name="swap" /></button>}
    </div>
    <HeistCard id={h.signature} unlock={h.edition && h.signature} />
    {!!h.loot.length && <div className="heistLinks">
      {h.loot.map(id => <CardLink key={id} id={id} note="Loot" />)}
    </div>}
    {!!h.edition && <section>
      <h3>{usesRoster(h) ? 'Signature preset' : 'Strategy & support cards'}</h3>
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

function Equipment({ h, pending, choose }: { h: Heist; pending?: string; choose: (id: string) => void }) {
  const gear = h.gear!
  const rig = rigFor(h)
  const gap = missingBreaker(h)
  const options = equipmentFor(h)
  const singleTool = options.filter(id => !breakerSlot(h, id)).length === 1
  const guards = { HQ: knownDefense(h, 'hq'), 'R&D': knownDefense(h, 'rd'), Archives: archiveGuard(h)?.ice }
  function coverage(id: string) {
    const slot = breakerSlot(h, id)
    if (!slot) return
    const type = ['barrier', 'code gate', 'sentry'][runnerFor(h).breakers.indexOf(slot)]
    const lanes = Object.entries(guards).filter(([, ice]) => ice && cards[ice].subtypes.includes(type))
      .map(([name]) => name)
    if (type === h.dossier?.ice) lanes.unshift('Main')
    return [type, ...lanes].join(' · ')
  }
  const used = rig.reduce((total, id) => total + (cards[id].memory ?? 0), 0)
  return <section>
    <div className="heistTitle">
      <h2>Install two for free</h2>
      <strong aria-live="polite"><Glyph name="memory" /> {4 - used} MU free</strong>
    </div>
    {(h.edition ?? 0) >= 9 && <p className="mobileGearIntel">{planFor(h)?.title ?? 'Plan unknown'} · {h.dossier?.ice ? 'Main ice · ' + h.dossier.ice : 'Ice unknown'}</p>}
    <p aria-live="polite">{gap
      ? 'No permanent breaker for ' + gap.against + '. Equip ' + title(gap.id) + (pinOnly(h) ? ' or pin it.' : ' or pack it in your sideboard.')
      : pinOnly(h) ? 'Pick two breakers, or one breaker and DreamNet.'
      : 'Pick a breaker, then a different class or a tool. Your spare costs credits to install.'}</p>
    {probeHost(h) && <p>Ghost Probe · Patched onto {title(probeHost(h)!)} while installed.</p>}
    {rig.includes('coalescence') && <CardLink id="coalescence" note="Already installed · 2 counters" />}
    <div className="heistGear" role="group" aria-label="Equipment">
      {options.map(id => {
        const base = breakerSlot(h, id)
        if (base && base !== id) return null
        const alt = base && alternateFor(h, base)
        const pick = (card: string) => <HeistCard key={card} id={card}
          selected={gear.includes(card)} pending={pending === card} select={() => choose(card)} />
        if (!base && !singleTool) return pick(id)
        const label = base ? coverage(id) : 'Tool'
        return <div className="heistLane" key={id} role="group" aria-label={label}>
          <small>{label}</small>
          {pick(id)}{alt && pick(alt)}
        </div>
      })}
    </div>
    <small>{opensWithBoomerang(h) ? 'Boomerang starts in hand · Mark one ice to break up to 2 subroutines' : 'In your deck · Temporary tools for other ice'}</small>
    <div className="heistLinks">{Object.entries(runnerFor(h).fallbacks).map(([id, n]) =>
      <CardLink key={id} id={id} note={n + '×'} />)}</div>
    <Opening h={h} />
  </section>
}

function NextLead({ c }: { c: Collection }) {
  const signature = featuredSignature(c)
  const h = planHeist(signature, maxSecurity(c), c.attempts + 1)
  const newCard = h.sites!.find(site => !c.unlocked.includes(site.loot))
  const target = newCard?.loot ?? signature
  const full = c.unlocked.length === signatures.length
  const perfect = full && h.security >= 3 && !c.perfect.includes(signature)
  const missingLoan = contactIds.find(id => recruited(c, id) && c.favors?.[id] === undefined)
  const pass = full && h.sites!.find(site => site.loot === 'docklands_pass')
  const goal = newCard ? missionName(newCard) : perfect ? 'Try for a Perfect heist'
    : (c.clears[signature] ?? 0) < h.security ? 'Clear Security ' + levels[h.security - 1] : 'Try another kit'
  return <div className="nextLead">
    <small>Next lead</small>
    <h2>{goal}</h2>
    <HeistCard id={target} unlock={target} note={newCard ? 'Available on your next route' : 'Suggested signature'} />
    {pass && <p>Start with {title(signature)} and pick up Docklands Pass at the {jobNames[pass.job]}.</p>}
    {missingLoan && <p>Invite the {network[missingLoan].name}. Earn their bonus to borrow {title(network[missingLoan].card)}.</p>}
    {full && <>
      <div className="masterMarks">
        <span><b>{Object.values(c.records ?? {}).filter(n => n === 4).length}/12</b> Matchups · IV</span>
        <span><b>{c.unlocked.filter(id => c.clears[id] === 4).length}/8</b> Signatures · IV</span>
        <span><b>{c.perfect.length}/8</b> Perfect</span>
        <span><b>{Object.values(c.favors ?? {}).filter(n => n === 4).length}/5</b> Contacts · IV</span>
      </div>
      {c.perfect.length < signatures.length && <p>Steal two systems and win on III or IV for a Perfect heist.</p>}
    </>}
  </div>
}

export function HeistScreen({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { profile, nav, conn } = frame
  const c = profile.heist
  const [signature, select] = useState(() => {
    const requested = 'signature' in nav.route && nav.route.signature
    return requested && c.unlocked.includes(requested) ? requested : featuredSignature(c)
  })
  const last = nav.games.find(m => m.heist?.attempt === c.attempts)?.heist
  const [runnerPick, setRunner] = useState<RunnerKey>()
  // On reload the collection can arrive before the lobby's match list.
  const runner = runnerPick ?? last?.runner ?? 'criminal'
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
  const [book, showBook] = useState(false)
  const [abandoning, askAbandon] = useState(false)
  const [gear, equip] = useState<string[]>([])
  const [selectingKit, pickKit] = useState(false)
  const [pending, replace] = useState<string>()
  const [preparing, prepare] = useState(false)
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [preparing])

  const previous = match?.heist
  const done = !!match && ended(match)
  const resume = !!match && !match.winner
  const options = !previous ? [] : done ? souvenirs(c, previous) :
    match.winner === 'runner' ? offers(previous) : []
  const unlockFor = (id: string) => previous && !done ? currentSignature(previous, id) : id
  const picked = reward && options.includes(reward) ? reward : previous?.bonus && !done ? options.at(-1) :
    options.find(id => !c.unlocked.includes(unlockFor(id))) ?? options[0]

  const next = !previous ? { ...planHeist(c.unlocked.includes(signature) ? signature : starterSignature,
    Math.min(security, maxSecurity(c)) as Security, c.attempts + 1, destination, contact), ...supplyFor(c), ...(lender && { lender }), runner, corp: undefined }
    : done || resume ? previous : nextHeist(previous, picked, focus, destination)
  const finale = !done && !resume && usesEquipment(next) && next.job === 'hq'
  const fitting = finale && (!!next.sites || preparing || !picked)
  const editable = usesRoster(next) && !done && !resume
  const usable = editable && validSideboard(sideboard, next)
  const h = {
    ...next, ...(finale && { gear }), ...(usable && { sideboard }),
    ...(!pinnedOpening(next) && editable && next.job === 'relay' && loan && runnerFor(next).breakers.includes(loan) && { gear: [loan] }),
  }
  const isTool = (id: string) => !breakerSlot(h, id)
  const gains = editable && previous ? choiceGains(previous, h) : []
  const canRefit = !!previous && !done && !resume && h.edition === 2 && h.loot.length > 0
  const banked = done ? bank(c, match, picked) : c
  const lesson = done ? nextLesson(match) : undefined
  const unlock = nextUnlock(c.unlocked.length)
  const unlockedNow = unlock && banked.unlocked.length >= unlock.count
  const action = done ? picked ? 'Keep ' + title(picked) : 'Return to Safehouse' :
    finale && !fitting ? 'Choose equipment' :
    !resume && urgentAudit(h, raid(h)) ? 'Enter urgent Audit' :
    (resume ? 'Resume ' : 'Enter ') + (raid(h) ? missionName(raid(h)!) : jobNames[h.job]) +
      (!resume && timedFinale(h) ? ' · ' + finaleTurns + ' turns' : '')

  function chooseLoot(id: string) {
    if (canRefit && focus === picked) refit(id)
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
      profile.setHeist(banked)
      nav.go('safehouse')
    }
    else if (resume) nav.watch(match.id)
    else if (finale && !fitting) prepare(true)
    else if (match) nav.solo({ heist: { previous: match.id, job: h.sites && h.job !== 'hq' ? h.job : undefined,
      reward: picked, focus: h.focus, gear: h.gear, sideboard: h.sideboard } })
    else nav.solo({ heist: { edition: heistEdition, ...(c.attempts > 0 && { contact, lender, collection: c }), runner, sideboard: h.sideboard, signature: h.signature, security: h.security, gear: h.gear, job: h.first, attempt: h.attempt } })
  }

  const choosing = !!picked && !fitting && (done || !h.sites)
  const heading = done ? debrief(match) : fitting ? 'Choose equipment' :
    choosing ? 'Choose one loot card' : h.sites && !resume && !trainingRaid(h) ?
      (h.stage === 1 ? 'Choose first raid' : 'Choose last raid') : jobNames[h.job]
  const choices = choosing && <div className="heistChoices" role="group" aria-label={done ? 'Signature unlock' : 'Loot'}>
    {options.map(id => {
      const kit = unlockFor(id)
      const old = done && previous?.loot.find(old => currentSignature(previous, old) === id)
      const partner = done && signatures.find(other => other !== id && contacts[other] === contacts[id])
      const progress = partner && (c.unlocked.includes(partner) ? 'Recruit the ' + contacts[id] : 'Then collect ' + title(partner) + ' for the ' + contacts[id])
      const note = old && old !== id ? 'Replaces ' + title(old) :
        done ? progress || contacts[id] : (id === previous?.bonusCard ? 'Bonus · ' : '') + (c.unlocked.includes(kit) ? 'Owned' : 'New')
      return <HeistCard key={id} id={id} selected={id === picked} select={() => chooseLoot(id)}
        note={note} unlock={kit} />
    })}
  </div>

  const liveRaid = h.sites && !done && h.job !== 'hq'
  return <main className="heistSheet" data-raid={h.sites ? h.job : undefined}>
    <header>
      <div><small>{h.corp && (h.corp === 'hb' ? 'HB' : corps[h.corp].name) + ' · '}Heist {two(h.attempt)} · Security {levels[h.security - 1]}</small>
        <h1>{heading}</h1>
      </div>
      <button aria-haspopup="dialog" onClick={() => showBook(true)} aria-label={'Collection · Signatures ' + c.unlocked.length + '/' + signatures.length}>
        <Glyph name="deck" /> <span>Collection</span> {c.unlocked.length}/{signatures.length}
      </button>
      <div className="heistRunInfo">
        {!h.sites ? <Route h={choosing && previous ? previous : h} /> :
          <HeistPath stage={h.stage} done={done} />}
        {previous && h.sites && <span className="raidByline">{runnerFor(h).title} · {title(h.signature)}</span>}
        {match && !done && <button className="bare heistAbandon" aria-haspopup="dialog"
          disabled={!conn.online} onClick={() => askAbandon(true)}>Abandon heist</button>}
      </div>
    </header>

    {!previous && <Crew h={h} c={c} runner={setRunner} signature={() => pickKit(true)} level={level} />}
    {liveRaid ? <Briefing h={h} collection={c} choose={resume ? undefined : choose} borrow={resume || pinnedOpening(h) ? undefined : borrow}
      invite={!previous && <Invite c={c} contact={contact} lender={lender} setLender={setSponsor}
        set={id => { invite(id); choose(id ? network[id].job : undefined) }} />}
      intel={<Intel h={h} />} opening={<Opening h={h} />} /> : <div className="heistGrid">
      {done ? <>
        <section>
          {lesson && <div className="raidNewContact"><b>{lesson.title}</b><span>{lesson.text}</span></div>}
          {picked ? <>
            <h2>Keep one signature</h2>
            <p>Start a future heist with this card and its support kit.</p>
            {choices}
          </> : <><h2>Heist settled</h2><p>No new signature to keep. Your Safehouse has your records and next route.</p></>}
          {!h.edition && <p>Your records carry over to the {title(currentSignature(h, h.signature))} kit.</p>}
        </section>
        <aside>
          <HeistRecord m={match} games={nav.games} />
          {h.attempt === 1 && <div className="raidNewContact">
            <b>Sideboard editor unlocked</b><span>Next heist, edit all six slots. Your pin still starts in hand.</span>
          </div>}
          {unlockedNow && <div className="raidNewContact">
            <b>{unlock.count} signatures · New gear</b><span>{unlock.reward}</span>
          </div>}
          <NewFavors c={c} next={banked} />
          <MatchupRecords records={banked.records} />
          {maxSecurity(banked) > maxSecurity(c) && <p><b>Security {levels[maxSecurity(banked) - 1]} unlocked.</b></p>}
          {h.job === 'hq' && h.sites && <Network h={h} summary />}
          {h.attempt === 1 && <p>Next time the three sites change and you choose the first raid.</p>}
          {picked && <><small>{title(picked)} kit</small><Kit id={picked} /></>}
        </aside>
      </> : fitting ? <>
        <Equipment h={h} pending={pending} choose={chooseGear} />
        <aside>
          <Intel h={h} fitting />
          {h.sites && <Network h={h} />}
          <div className="heistTitle">
            <strong>You {headquartersCredits(h)}₡ · Corp {finaleBudget(h)}₡ · {timedFinale(h) ? '7 points by turn ' + finaleTurns : 'Play to 7'}</strong>
            {picked && !h.sites && <button className="bare" onClick={() => { replace(undefined); prepare(false) }}>
              <Glyph name="back" />Change loot
            </button>}
          </div>
          {h.security >= 3 && h.caches === 2 && <p><b>Win here for a Perfect heist.</b></p>}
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

    <footer className="heistActions">
      {editable && !pending && <Sideboard h={h} gains={gains} goal={raid(h) ? missionGoal(raid(h)!) : goals[h.job]} reset={!!sideboard && !usable} save={edit} />}
      {conn.heistProblem && <p role="status" className="heistProblem">{conn.heistProblem}</p>}
      {pending ? <div className="heistReplace" role="group" aria-label="Replace equipment">
        <span aria-live="polite">Equip {title(pending)}</span>
        {gear.map(id => <button key={id} onClick={() => chooseGear(id)}>Replace {title(id)}</button>)}
        <button className="bare" onClick={() => replace(undefined)}>Cancel</button>
      </div> : <>
        {finale && (!fitting || !validGear(gear, h)) ?
          <span aria-live="polite">{!fitting ? title(picked!) :
            gear.some(isTool) ? 'Pick a breaker' : gear.length + ' / 2 selected'}</span> :
          <InspectDeck id="heist" deck={heistDeck(h)} />}
        <button className="primary" disabled={!conn.online || !!conn.heistProblem || (fitting && !validGear(gear, h))}
          onClick={advance}>{action}<Icon name="arrow" /></button>
      </>}
    </footer>
    {abandoning && match && !done && <AbandonHeist match={match} close={() => askAbandon(false)} />}
    {selectingKit && <Modal label="Choose signature" close={() => pickKit(false)}>
      <h2>Choose signature</h2>
      <div className="heistRoster">{c.unlocked.map(id =>
        <HeistCard key={id} id={id} unlock={id} selected={h.signature === id}
          select={() => { select(id); pickKit(false) }} />)}</div>
    </Modal>}
    {book && <CollectionBook collection={c} signature={currentSignature(h, h.signature)}
      migrated={!!profile.data.heist && !profile.data.heist.edition}
      choose={previous ? undefined : select} close={() => showBook(false)} />}
  </main>
}

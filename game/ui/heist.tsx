import { useLayoutEffect, useState } from 'react'
import { cards } from '../catalog.ts'
import {
  bank, contacts, currentSignature, ended, firstHeist, heistEdition, isPerfect, jobNames, maxSecurity, nextHeist, nextRule, offers,
  rules, signatures, souvenirs, starterSignature, usesEquipment, type Collection, type Heist, type Job, type Prep, type Rule, type RunnerKey, type Security,
} from '../heist/model.ts'
import { equipmentFor, kits, rigFor, runnerFor, validGear, validSideboard } from '../heist/kits.ts'
import { archiveGuard, corpPlans, corps, planFor, type CorpKey } from '../heist/plans.ts'
import { headquartersCredits, heistDeck, openingGrip, prepCreditBonus, prepKit, prepTurns } from '../heist/rules.ts'
import { guestExpired, type Brief } from '../protocol.ts'
import type { View } from '../types.ts'
import type { SessionFrame } from './Frame.tsx'
import { InspectDeck } from './deckPicker.tsx'
import { HeistSides, MatchupRecords, Sideboard } from './heistLoadout.tsx'
import { Glyph, Icon } from './icons.tsx'
import { Details, Modal, identityName, two } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'
import { PrepTimer } from './table/PrepTimer.tsx'
import './heist.css'

const goals: Record<Job, string> = {
  warehouse: 'Breach Archives, then HQ.',
  lab: 'Breach R&D on two different turns.',
  hq: 'Steal 7 agenda points. Any server counts.',
}
const tips: Record<string, string> = {
  docklands_pass: 'See an extra card on your first HQ breach each turn.',
  swift: 'Recover a click on your first run event each turn.',
  conduit: 'Dig deeper into R&D with repeat runs.',
  wake_implant_v2a_jrj: 'Charge up on HQ. Spend counters for extra R&D accesses.',
  pichacao: 'Gain a click when you pass the chosen ice.',
  chisel: 'Wear down a piece of ice until you trash it.',
  tsakhia_bankhar_gantulga: 'Take net damage in place of subroutines.',
  jeitinho: 'Run all three centrals in a turn. Score three copies to win.',
  cleaver: 'Break barriers', makler: 'Break barriers', pressure_spike: 'Break barriers',
  unity: 'Break code gates', sang_kancil: 'Break code gates', buzzsaw: 'Break code gates',
  carmen: 'Break sentries', boi_tata: 'Break sentries', orca: 'Break sentries',
  dreamnet: 'Draw on your first successful run',
  cacophony: 'Trash or steal to fill Archives',
  azimat: '2 recurring credits to trash cards',
  k2cp_turbine: '+2 strength to non-AI breakers',
  // Jobs from earlier editions retain their original stock.
  jailbreak: 'Draw and access an extra card on HQ or R&D.',
  bravado: 'Get paid to run a protected server.',
  boomerang: 'Break two subroutines on the chosen ice.',
  tread_lightly: 'Make ice cost 3 more to rez during a run.',
  overclock: 'Get 5 credits to spend on a run.',
}
const icons = { warehouse: 'archives', lab: 'rd', hq: 'hq' } as const
const levels = ['I', 'II', 'III']
const hasJeitinho = (h: Heist) => h.signature === 'jeitinho' || h.loot.includes('jeitinho')
const title = (id: string) => id === 'tsakhia_bankhar_gantulga' ? 'Bankhar'
  : id === 'wake_implant_v2a_jrj' ? 'WAKE Implant' : cards[id].title

// Opening an older result from history must never make it the next job.
export function pendingHeist(games: Brief[], collection: Collection) {
  return games.filter(m => m.heist && m.heist.attempt > collection.attempts && !guestExpired(m))
    .sort((a, b) => b.heist!.attempt - a.heist!.attempt || b.heist!.stage - a.heist!.stage)[0]
}

const sabotageTip = <section className="futureKit">
  <small>Sabotage 3</small>
  <p>The Corp sends three cards to Archives. It picks from HQ and takes the rest unseen from the top of R&amp;D. Breach Archives to steal any agendas there.</p>
</section>

function CardLink({ id, note }: { id: string; note?: string }) {
  const [detail, show] = useState(false)
  const card = cards[id]
  return <>
    <button className="heistLink" data-preview={card.art} aria-label={'Inspect ' + card.title}
      aria-haspopup="dialog" onClick={() => show(true)}>
      {note && <span>{note}</span>}{card.type === 'identity' ? identityName(card.title) : title(id)}
    </button>
    {detail && <Modal wide label={card.title} close={() => show(false)}>
      <Details card={card}>{id === 'cacophony' && sabotageTip}</Details>
    </Modal>}
  </>
}

function Kit({ id }: { id: string }) {
  return <>
    <p>{kits[id].plan}</p>
    <div className="heistLinks">{kits[id].support.map(s => <CardLink key={s} id={s} note="2×" />)}</div>
  </>
}

function HeistCard({ id, note, select, selected, unlock, preview, pending }: {
  id: string; note?: string; select?: () => void; selected?: boolean
  unlock?: string; preview?: boolean; pending?: boolean
}) {
  const [inspect, show] = useState(false)
  const c = cards[id]
  const read = () => show(true)
  return <div className="heistCard" data-selected={selected || undefined} data-pending={pending || undefined}>
    <button className="heistPick" data-preview={select ? undefined : c.art} onClick={select ?? read}
      aria-label={select ? c.title : 'Inspect ' + c.title}
      aria-description={[note, tips[id]].filter(Boolean).join('. ')}
      aria-pressed={select && selected} aria-haspopup={select ? undefined : 'dialog'}>
      <span className="heistArt" style={{ backgroundImage: 'url(' + c.art + ')' }} />
      <span className="heistCaption">
        {note && <small>{note}</small>}
        <strong>{title(id)}</strong>
        {!preview && <span>{tips[id]}</span>}
      </span>
      {selected && <span className="heistChosen"><Glyph name="check" /></span>}
    </button>
    {select && <button className="heistRead" data-preview={c.art} aria-label={'Inspect ' + c.title} aria-haspopup="dialog" onClick={read}>
      <Glyph name="info" />
    </button>}
    {inspect && <Modal wide label={c.title} close={() => show(false)}>
      <Details card={c}>
        {id === 'cacophony' && sabotageTip}
        {unlock && <section className="futureKit">
          <small>{unlock === id ? 'As your signature' : 'Future signature · ' + title(unlock)}</small>
          <Kit id={unlock} />
        </section>}
      </Details>
    </Modal>}
  </div>
}

function CollectionBook({ collection, signature, choose, migrated, close }: {
  collection: Collection; signature: string; choose?: (id: string) => void; migrated: boolean; close: () => void
}) {
  const { unlocked, clears } = collection
  return <Modal wide close={close} label="Signature kits">
    <small>{unlocked.length}/{signatures.length} unlocked
      {maxSecurity(collection) === 3 && <> · {unlocked.filter(id => clears[id] === 3).length}/{signatures.length} cleared III</>}
    </small>
    <h2>Signature kits</h2>
    <p>Keep one new loot card per heist to unlock its kit. Inspect any signature for its strategy and support cards.</p>
    <MatchupRecords records={collection.records} />
    {migrated && <p>Your unlocks and records carry over to these kits.</p>}
    {[...new Set(Object.values(contacts))].map(name => {
      const ids = signatures.filter(id => contacts[id] === name)
      return <section className="contactCards" key={name}>
        <h3><Glyph name={ids.some(id => unlocked.includes(id)) ? 'account' : 'lock'} /> {name}</h3>
        {ids.map(id => {
          const owned = unlocked.includes(id), clear = clears[id]
          return <HeistCard key={id} id={id} unlock={id} selected={id === signature}
            note={collection.perfect.includes(id) ? 'Perfect heist' : clear ? 'Cleared ' + levels[clear - 1] :
              owned ? 'Available' : 'Locked'}
            select={choose && owned ? () => { choose(id); close() } : undefined} />
        })}
      </section>
    })}
  </Modal>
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
  const security = fitting && h.security > 1
  const ids = [...new Set([...h.intel, ...(view?.heist?.intel ?? []), ...Object.values(h.scouts ?? {}).filter(id => id !== null)])]
  const status = (s: 'hq' | 'rd') => view?.heist?.scouted?.includes(s) ? 'Report pending' :
    h.job === 'hq' ? 'Unknown' : s === 'hq' ? 'Breach HQ' : 'Breach R&D'
  return <section className="heistIntel">
    <small>Finale intel</small>
    {usesEquipment(h) && <div className="heistSignals">
      <span><small>Corp plan</small><strong>{plan?.title ?? status('hq')}</strong>
        {plan?.counterplay}</span>
      <span><small>Main ice · 11/15</small><strong>{ice ?? status('rd')}</strong>
        Guards Server 1</span>
    </div>}
    {h.edition && h.security > 1 && <div className="heistLinks heistGuards" aria-label="Starting ice">
      {(['hq', 'rd'] as const).map(server => {
        const name = server === 'hq' ? 'HQ' : 'R&D', id = h.scouts?.[server]
        return id ? <CardLink key={server} id={id} note={name + ' · ' + cards[id].subtypes[0]} /> :
          <span key={server}>{name} · {id === null ? 'No ice' : view?.heist?.scouted?.includes(server) ? 'Pending' : 'Unknown'}</span>
      })}
      {archives && (archives.ice
        ? <CardLink id={archives.ice} note={'Archives · ' + cards[archives.ice].subtypes[0]} />
        : <span>Archives · Guarded</span>)}
    </div>}
    {!usesEquipment(h) && h.security === 1 && <p>No starting ice. The same ice can appear at every site.</p>}
    {(!!ids.length || plan || security) && <details open={!usesEquipment(h) || undefined}>
      <summary>{[security && rules[h.rule].title, plan && 'Counterplay', !!ids.length && 'Known ice'].filter(Boolean).join(' · ')}</summary>
      {security && <SecurityRule h={h} />}
      {plan && <p>{plan.summary}</p>}
      <div className="heistLinks">{ids.map(id => <CardLink key={id} id={id} note={cards[id].subtypes[0]} />)}</div>
    </details>}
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
  const { rig, hand } = hq ? { rig: rigFor(h), hand: openingGrip(h) } : prepKit(h)
  return <details>
    <summary>Opening hand &amp; rig</summary>
    <small>In your first hand</small>
    <div className="heistLinks">{hand.map(id => <CardLink key={id} id={id} />)}</div>
    {hq && <p>A mulligan reshuffles your hand.</p>}
    {!!rig.length && <><small>Installed</small>
      <div className="heistLinks">{rig.map(id => <CardLink key={id} id={id} />)}</div></>}
    {hasJeitinho(h) && <p>Run HQ, R&D and Archives successfully in one turn to score your installed Jeitinho at turn end. Score three copies on three different turns to win.</p>}
  </details>
}

function PrepInfo({ h }: { h: Heist }) {
  const loot = offers(h)
  if (h.bonusCard && !h.bonus) loot.push(h.bonusCard)
  return <>
    <small>Pick one on success{h.edition && ' · +' + prepCreditBonus + ' finale credits'}</small>
    <div className="heistPrizes">{loot.map(id => <HeistCard key={id} id={id} preview
      note={id === h.bonusCard ? 'Bonus' : undefined} unlock={currentSignature(h, id)} />)}</div>
    <details>
      <summary>Risks &amp; rewards</summary>
      {h.job === 'warehouse' && <p>Both breaches can count on the same turn.</p>}
      {h.bonusCard && <p>Finish early and you can risk this job’s rewards. Breach Server 1 before lockdown to add the bonus card to your choices.</p>}
      <p>Miss the deadline and you move on without this job’s rewards. Flatlining or conceding ends the heist. You can still keep one new signature from earlier loot.</p>
      {usesEquipment(h) && <p>At Headquarters, choose two cards to start installed. Win the finale to unlock higher security.</p>}
      <p>You can leave and resume. Rewind is off.</p>
    </details>
  </>
}

function firstTip(h: Heist) {
  const warehouse = h.job === 'warehouse'
  const id = runnerFor(h).breakers[warehouse ? 2 : 1]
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
    <h3>{jobNames[h.job]} · {h.stage}/3</h3>
    <Mission h={h} pushing={view.heist?.pushing} />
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
  if (!collection || !m.heist) return 'Heist'
  if (ended(m)) return souvenirs(collection, m.heist).length ? 'Keep a signature' : 'Finish heist'
  return m.winner === 'runner' ? 'Choose loot' :
    m.heist.stage === 2 && usesEquipment(m.heist) ? 'Choose equipment' : 'Next job'
}

export function HeistResult({ m }: { m: Brief }) {
  const h = m.heist!
  return <>
    <h1 className="milestone">{debrief(m)}</h1>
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
    {!!h.edition && <details>
      <summary>{h.edition === 5 ? 'Signature preset' : 'Strategy & support cards'}</summary>
      <Kit id={h.focus ?? h.signature} />
      <CardLink id={runnerFor(h).identity} note="Runner" />
    </details>}
  </>
}

function Settings({ h, collection, change }: {
  h: Heist; collection: Collection; change: (security: Security, rule: Rule) => void
}) {
  if (maxSecurity(collection) === 1) return null
  return <details className="heistSettings">
    <summary>Security {levels[h.security - 1]} · {h.security === 1 ? 'Standard' : rules[h.rule].title}</summary>
    <label>Security
      <select value={h.security} onChange={e => change(Number(e.target.value) as Security, h.rule)}>
        <option value={1}>I · Medium</option><option value={2}>II · Medium + ice</option>
        {maxSecurity(collection) > 2 && <option value={3}>III · Hard finale</option>}
      </select>
    </label>
    {h.security >= 2 && <label>Finale rule
      <select value={h.rule} onChange={e => change(h.security, e.target.value as Rule)}>
        {Object.entries(rules).map(([id, r]) => <option key={id} value={id}>{r.title}</option>)}
      </select>
    </label>}
    <SecurityRule h={h} />
  </details>
}

function Refit({ h, choose }: { h: Heist; choose: (id: string) => void }) {
  const active = h.focus ?? h.signature
  return <details>
    <summary>Refit · {title(active)}</summary>
    <div className="heistLinks" role="group" aria-label="Support kit">
      {[h.signature, ...h.loot].map(id => <button key={id} onClick={() => choose(id)}
        aria-pressed={active === id}>{title(id)}</button>)}
    </div>
    <Kit id={active} />
  </details>
}

function Equipment({ h, pending, choose }: { h: Heist; pending?: string; choose: (id: string) => void }) {
  const gear = h.gear!
  const rig = rigFor(h)
  const used = rig.reduce((total, id) => total + (cards[id].memory ?? 0), 0)
  return <section>
    <div className="heistTitle">
      <h2>Install two for free</h2>
      <strong aria-live="polite"><Glyph name="memory" /> {4 - used} MU free</strong>
    </div>
    <p>Bring at least one breaker. The others stay behind.</p>
    {rig.includes('coalescence') && <CardLink id="coalescence" note="Already installed · 2 counters" />}
    <div className="heistGear" role="group" aria-label="Equipment">
      {equipmentFor(h).map(id => <HeistCard key={id} id={id}
        selected={gear.includes(id)} pending={pending === id} select={() => choose(id)} />)}
    </div>
    <small>In your deck · Temporary tools for other ice</small>
    <div className="heistLinks">{Object.entries(runnerFor(h).fallbacks).map(([id, n]) =>
      <CardLink key={id} id={id} note={n + '×'} />)}</div>
    <Opening h={h} />
  </section>
}

export function HeistScreen({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { profile, nav, conn } = frame
  const c = profile.heist
  const [signature, select] = useState(() => {
    if (c.unlocked.length < signatures.length) return c.unlocked.at(-1)!
    const mastery = (id: string) => c.perfect.includes(id) ? 4 : c.clears[id] ?? 0
    return [...c.unlocked].reverse().sort((a, b) => mastery(a) - mastery(b))[0]
  })
  const last = nav.games.find(m => m.heist?.attempt === c.attempts)?.heist
  const [runnerPick, setRunner] = useState<RunnerKey>()
  const [corpPick, setCorp] = useState<CorpKey>()
  // On reload the collection can arrive before the lobby's match list.
  const runner = runnerPick ?? last?.runner ?? 'criminal'
  const corp = corpPick ?? last?.corp ?? 'jinteki'
  const [sideboard, edit] = useState<string[]>()
  const [security, level] = useState(maxSecurity(c))
  const [rule, setRule] = useState(nextRule(c.attempts + 1))
  const [first, choose] = useState<Prep>('warehouse')
  const [reward, pick] = useState<string>()
  const [focus, refit] = useState<string>()
  const [book, showBook] = useState(false)
  const [gear, equip] = useState<string[]>([])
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

  const next = !previous ? { ...firstHeist(c.unlocked.includes(signature) ? signature : starterSignature,
    Math.min(security, maxSecurity(c)) as Security, rule, first, c.attempts + 1), runner, corp }
    : done || resume ? previous : nextHeist(previous, picked, focus)
  const finale = !done && !resume && usesEquipment(next) && next.job === 'hq'
  const fitting = finale && (preparing || !picked)
  const editable = next.edition === 5 && !done && !resume
  const usable = editable && validSideboard(sideboard, next)
  const h = {
    ...next, ...(finale && { gear }), ...(usable && { sideboard }),
  }
  const isTool = (id: string) => !runnerFor(h).breakers.includes(id)
  const canRefit = !!previous && !done && !resume && h.edition === 2 && h.loot.length > 0
  const banked = done ? bank(c, match, picked) : c
  const action = done ? picked ? 'Keep ' + title(picked) : 'Plan another heist' :
    finale && !fitting ? 'Choose equipment' : (resume ? 'Resume ' : 'Enter ') + jobNames[h.job]

  function chooseLoot(id: string) {
    if (canRefit && focus === picked) refit(id)
    pick(id)
  }
  function chooseGear(id: string) {
    if (gear.includes(id)) {
      equip(pending ? gear.map(old => old === id ? pending : old) : gear.filter(old => old !== id))
      replace(undefined)
    } else if (isTool(id) && gear.some(isTool)) {
      equip(gear.map(item => isTool(item) ? id : item))
      replace(undefined)
    } else if (gear.length === 2) replace(pending === id ? undefined : id)
    else equip([...gear, id])
  }
  function advance() {
    if (done) profile.setHeist(banked)
    else if (resume) nav.watch(match.id)
    else if (finale && !fitting) prepare(true)
    else if (match) nav.solo({ heist: { previous: match.id, reward: picked, focus: h.focus, gear: h.gear, sideboard: h.sideboard } })
    else nav.solo({ heist: { edition: heistEdition, runner, corp, sideboard: h.sideboard, signature: h.signature, security: h.security, rule, job: first, attempt: h.attempt } })
  }

  const choosing = !!picked && !fitting
  const heading = done ? debrief(match) : fitting ? 'Choose equipment' :
    choosing ? 'Choose one loot card' : jobNames[h.job]
  const choices = choosing && <div className="heistChoices" role="group" aria-label={done ? 'Signature unlock' : 'Loot'}>
    {options.map(id => {
      const kit = unlockFor(id)
      const old = done && previous?.loot.find(old => currentSignature(previous, old) === id)
      const note = old && old !== id ? 'Replaces ' + title(old) :
        done ? contacts[id] : (id === previous?.bonusCard ? 'Bonus · ' : '') + (c.unlocked.includes(kit) ? 'Owned' : 'New')
      return <HeistCard key={id} id={id} selected={id === picked} select={() => chooseLoot(id)}
        note={note} unlock={kit} />
    })}
  </div>

  return <main className="heistSheet">
    <header>
      <div><small>{h.corp === 'hb' ? 'HB' : corps[h.corp ?? 'jinteki'].name} heist {two(h.attempt)} · Security {levels[h.security - 1]}</small>
        <h1>{heading}</h1>
      </div>
      <button aria-haspopup="dialog" onClick={() => showBook(true)} aria-label={'Signatures ' + c.unlocked.length + '/' + signatures.length}>
        <Glyph name="deck" /> <span>Signatures</span> {c.unlocked.length}/{signatures.length}
      </button>
      <Route h={choosing && previous ? previous : h} />
    </header>

    <div className="heistGrid">
      {done ? <>
        <section>
          {picked ? <>
            <h2>Keep one signature</h2>
            <p>Unlock its kit for future heists.</p>
            {choices}
          </> : <><h2>{title(h.signature)}</h2><p>No new signatures this time.</p></>}
          {!h.edition && <p>Your records carry over to the {title(currentSignature(h, h.signature))} kit.</p>}
        </section>
        <aside>
          <small>Heist record</small>
          <h3>{match.winner === 'runner' ? 'Cleared security ' + levels[h.security - 1] : match.reason}</h3>
          <p>{runnerFor(h).title} · {title(h.signature)} · {jobNames[h.job]}</p>
          <MatchupRecords records={banked.records} />
          {maxSecurity(banked) > maxSecurity(c) && <p><b>Security {levels[maxSecurity(banked) - 1]} unlocked.</b></p>}
          {h.attempt === 1 && <p>Next time, choose your first site and risk your loot for a bonus option.</p>}
          {picked && <><small>{title(picked)} kit</small><Kit id={picked} /></>}
        </aside>
      </> : fitting ? <>
        <aside>
          <Intel h={h} fitting />
          <div className="heistTitle">
            <strong>{headquartersCredits(h)} credits · Play to 7</strong>
            {picked && <button className="bare" onClick={() => { replace(undefined); prepare(false) }}>
              <Glyph name="back" />Change loot
            </button>}
          </div>
          {h.security === 3 && h.caches === 2 && <p><b>Win here for a Perfect heist.</b></p>}
        </aside>
        <Equipment h={h} pending={pending} choose={chooseGear} />
      </> : choosing ? <>
        <section>
          <small>{debrief(match!)}{h.edition && ' · +' + prepCreditBonus + ' finale credits'}</small>
          <p>{canRefit ? 'Add one card. You can change your support kit.' : 'Your pick starts in hand next job.'}</p>
          {choices}
          {editable && <small>{title(picked!)} adds two options to your sideboard</small>}
          {canRefit && <Refit h={h} choose={refit} />}
          <details>
            <summary>Deck changes</summary>
            <p>Two copies replace {previous?.loot.length ? 'Verbal Plasticity' : 'Side Hustle'}.
              {picked === 'jeitinho' && ' A third Jeitinho replaces one Daily Casts.'}
              {usesEquipment(h) && h.edition !== 5 && ' Your signature and its support cards stay in the deck.'}</p>
          </details>
        </section>
        <aside>
          <small>Next · {jobNames[h.job]}</small>
          <h3>{goals[h.job]}</h3>
          {h.job !== 'hq' && <p>{prepTurns} Runner turns before lockdown.</p>}
          <Intel h={h} />
          {!finale && <details><summary>Job briefing</summary><Mission h={h} /></details>}
        </aside>
      </> : <>
        <section>
          {!previous && <HeistSides h={h} runner={setRunner} corp={setCorp} records={c.records} />}
          {!previous && h.attempt > 1 && <div className="heistSites" role="group" aria-label="First job">
            {(['warehouse', 'lab'] as const).map(j => <button key={j} onClick={() => choose(j)}
              aria-pressed={first === j}>{jobNames[j]}</button>)}
          </div>}
          <Mission h={h} />
          {canRefit && <Refit h={h} choose={refit} />}
        </section>
        <aside>
          <Signature h={h} change={!previous && c.unlocked.length > 1 ? () => showBook(true) : undefined} />
          {!previous ? <>
            <Settings h={h} collection={c} change={(s, r) => { level(s); setRule(r) }} />
            <p>{h.security === 3 ? 'Secure both bonuses and win for a Perfect heist.' :
              'Raid two sites, then play to 7 at Headquarters. Keep one new signature, even after a loss.'}</p>
          </> : <Intel h={h} />}
        </aside>
      </>}
    </div>

    <footer className="heistActions">
      {editable && !pending && <Sideboard h={h} goal={goals[h.job]} reset={!!sideboard && !usable} save={edit} />}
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
    {book && <CollectionBook collection={c} signature={currentSignature(h, h.signature)}
      migrated={!!profile.data.heist && !profile.data.heist.edition}
      choose={previous ? undefined : select} close={() => showBook(false)} />}
  </main>
}

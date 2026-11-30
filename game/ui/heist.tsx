import { useLayoutEffect, useState } from 'react'
import { cards } from '../catalog.ts'
import {
  bank, contacts, ended, firstHeist, isPerfect, jobNames, maxSecurity, nextHeist, nextRule, offers,
  rules, signatures, souvenirs, type Collection, type Heist, type Job, type Prep, type Rule, type Security,
} from '../heist/model.ts'
import { heistDeck, prepKit, prepTurns } from '../heist/rules.ts'
import { guestExpired, type Brief } from '../protocol.ts'
import type { View } from '../types.ts'
import type { SessionFrame } from './Frame.tsx'
import { InspectDeck } from './deckPicker.tsx'
import { Glyph, Icon } from './icons.tsx'
import { Details, Modal, two } from './shared.tsx'
import { LessonText } from './table/LessonText.tsx'
import './heist.css'

const goals: Record<Job, string> = {
  warehouse: 'Breach Archives, then HQ. Both can count on the same turn.',
  lab: 'Breach R&D on two different turns.',
  hq: 'Steal 7 agenda points before Jinteki scores 7. Any server counts.',
}
const tips: Record<string, string> = {
  jailbreak: 'Draw and see an extra card on HQ or R&D.',
  docklands_pass: 'See an extra card on your first HQ breach each turn.',
  swift: 'Get a click back on your first run event each turn.',
  bravado: 'Get paid to run a server protected by ice.',
  boomerang: 'Break up to two subroutines on a chosen piece of ice.',
  tread_lightly: 'Make ice cost 3 more to rez during a run.',
  conduit: 'See deeper into R&D with repeated runs.',
  overclock: 'Get 5 credits to spend during a run.',
}
const icons = { warehouse: 'archives', lab: 'rd', hq: 'hq' } as const
const lockout = 'Miss the deadline and you move on without this job’s loot. Flatlining or conceding ends the heist.'
const levels = ['I', 'II', 'III']

// Opening an older result from history must never make it the next job.
export function pendingHeist(games: Brief[], collection: Collection) {
  return games.filter(m => m.heist && m.heist.attempt > collection.attempts && !guestExpired(m))
    .sort((a, b) => b.heist!.attempt - a.heist!.attempt || b.heist!.stage - a.heist!.stage)[0]
}

function HeistCard({ id, note, select, selected, compact }: {
  id: string; note?: string; select?: () => void; selected?: boolean; compact?: boolean
}) {
  const [inspect, show] = useState(false)
  const c = cards[id]
  const read = () => show(true)
  return <div className="heistCard" data-selected={selected || undefined} data-compact={compact || undefined}>
    <button data-preview={c.art} onClick={select ?? read} aria-pressed={select && selected}
      aria-haspopup={!select ? 'dialog' : undefined}>
      {!compact && <img src={c.art} alt="" />}
      <span>
        {note && <small>{note}</small>}
        <strong>{c.title} {selected && <Glyph name="check" />}</strong>
        {!compact && tips[id]}
      </span>
    </button>
    {select && <button className="bare" aria-label={'Inspect ' + c.title} aria-haspopup="dialog" onClick={read}>
      <Glyph name="info" />
    </button>}
    {inspect && <Modal wide label={c.title} close={() => show(false)}><Details card={c} /></Modal>}
  </div>
}

function CollectionBook({ collection, signature, choose, close }: {
  collection: Collection; signature: string; choose?: (id: string) => void; close: () => void
}) {
  const { unlocked, clears } = collection
  return <Modal wide close={close} label="Signature cards">
    <small>{unlocked.length}/{signatures.length} unlocked
      {maxSecurity(collection) === 3 && <> · {unlocked.filter(id => clears[id] === 3).length}/{signatures.length} cleared III</>}
    </small>
    <h2>Signature cards</h2>
    <p>Bring one on every job. At the end of a heist, keep one new loot card to use as a signature. Each card records the highest security you’ve beaten with it.</p>
    {[...new Set(Object.values(contacts))].map(name => {
      const ids = signatures.filter(id => contacts[id] === name)
      const met = ids.some(id => unlocked.includes(id))
      return <section className="contactCards" key={name}>
        <h3><Glyph name={met ? 'account' : 'lock'} /> {name}</h3>
        {ids.map(id => {
          const owned = unlocked.includes(id), clear = clears[id]
          return <HeistCard key={id} id={id} selected={id === signature}
            note={collection.perfect.includes(id) ? 'Perfect heist' : clear ? 'Cleared ' + levels[clear - 1] :
              owned ? 'Available' : 'Locked'}
            select={choose && owned ? () => { choose(id); close() } : undefined} />
        })}
      </section>
    })}
  </Modal>
}

function Route({ h, done }: { h: Heist; done: boolean }) {
  const route: Job[] = [h.first, h.first === 'lab' ? 'warehouse' : 'lab', 'hq']
  return <ol className="heistRoute" aria-label="Heist route">
    {route.map((job, i) => <li key={job} aria-current={i + 1 === h.stage ? 'step' : undefined}
      data-past={i + 1 < h.stage || undefined}>
      <Icon name={icons[job]} />
      <span><small>{two(i + 1)}{i + 1 === h.stage && done && ' · End'}</small>
        <strong>{jobNames[job]}</strong></span>
    </li>)}
  </ol>
}

function Intel({ ids }: { ids: string[] }) {
  return <section className="iceIntel">
    <small>Known ice · {ids.length}</small>
    <p>Jinteki uses the same mix of ice at all three sites. {ids.length === 0 && 'Ice you see will be listed here.'}</p>
    {ids.length > 0 && <div className="heistChips">{ids.map(id => <HeistCard key={id} compact id={id}
      note={cards[id].subtypes.slice(0, 1).join(' ').replace('_', ' ')} />)}</div>}
  </section>
}

function SecurityRule({ h }: { h: Heist }) {
  return h.security === 1 ? null : <p className="securityRule">
    <b>{rules[h.rule].title}</b> · {rules[h.rule].text}
    {' Jinteki starts the finale with ice on ' + (h.security === 3 ? 'HQ and R&D.' : 'HQ.')}
  </p>
}

function JobDetails({ h }: { h: Heist }) {
  if (h.job === 'hq') return <>
    <p>The rig starts empty. Your first hand includes your signature{h.loot.length > 0 && ' and your newest loot card'}. A mulligan reshuffles everything.</p>
    <SecurityRule h={h} />
  </>
  return <>
    <p>{prepKit(h).rig.includes('carmen') ? 'Carmen starts installed. Use Mutual Favor to find another breaker.' :
      h.job === 'warehouse' ? 'Watch for sentries on Archives. Carmen in your opening hand can break them.' :
      'Unity starts installed. Use it to get past code gates.'}</p>
    <small>Loot · Choose one on success</small>
    <div className="heistChips">
      {offers(h).map(id => <HeistCard key={id} id={id} compact />)}
      {h.bonusCard && !h.bonus && <HeistCard compact id={h.bonusCard} note="Bonus option" />}
    </div>
    {h.bonusCard && <p>Finish early and you can risk this job’s loot. Breach Server 1 before lockdown for the bonus option.</p>}
    <p>{lockout}</p>
  </>
}

function Loadout({ h }: { h: Heist }) {
  return <div className="heistChips">
    <HeistCard compact id={h.signature} note="Signature" />
    {h.loot.map(id => <HeistCard key={id} compact id={id} note="Loot" />)}
  </div>
}

export function HeistTracker({ heist: h, view, details }: { heist: Heist; view: View; details: () => void }) {
  const { pushing, progress } = view.heist!
  const title = view.winner ? jobNames[h.job] : h.job === 'hq' ? 'Steal 7 points'
    : pushing ? 'Breach Server 1' : progress === 2 ? 'Leave or push?' : h.job === 'lab' ? 'R&D · ' + progress + '/2 turns'
    : progress ? 'Breach HQ' : 'Breach Archives'
  return <button className="objectiveTrack" aria-haspopup="dialog" onClick={details} title={goals[h.job]}>
    <span className="objectiveHead">
      <span><Glyph name="diamond" /> {jobNames[h.job]}</span>
      <span className={h.job !== 'hq' && view.turn >= prepTurns ? 'danger' : undefined}>
        {view.turn ? 'Turn ' + view.turn + (h.job === 'hq' ? '' : '/' + prepTurns) : 'Setup'}
      </span>
    </span>
    <span className="objectiveBody" aria-live="polite"><strong>{title}</strong>
      {h.job === 'hq' && h.security >= 2 && <span className="checks">{rules[h.rule].title}</span>}
    </span>
  </button>
}

export function HeistObjective({ heist: h, view }: { heist: Heist; view: View }) {
  return <section className="heistObjective">
    <small>Heist · Job {h.stage}/3</small>
    <h2>{jobNames[h.job]}</h2>
    <p><LessonText>{view.heist?.pushing ? 'Breach Server 1 to secure the loot.' : goals[h.job]}</LessonText>
      {h.job !== 'hq' && ' You have until the end of Runner turn ' + prepTurns + '.'}</p>
    <JobDetails h={h} />
    <Loadout h={h} />
    <Intel ids={[...new Set([...h.intel, ...view.heist!.intel])]} />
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
  return m.winner === 'runner' ? 'Choose loot' : 'Next job'
}

export function HeistResult({ m }: { m: Brief }) {
  const h = m.heist!
  return <>
    <h1 className="milestone">{debrief(m)}</h1>
    {!ended(m) && <p>{m.winner === 'runner'
      ? 'Take one card from the ' + jobNames[h.job].toLowerCase() + ' into the rest of the heist.'
      : 'No loot from this job. Your intel carries over to ' + jobNames[nextHeist(h).job] + '.'}</p>}
  </>
}

function Plan({ h, collection, choose, change, book }: {
  h: Heist; collection: Collection; choose: (job: Prep) => void
  change: (security: Security, rule: Rule) => void; book: () => void
}) {
  return <>
    <small>Starting kit</small>
    <h2>Signature card</h2>
    <HeistCard id={h.signature} note={contacts[h.signature] + (collection.unlocked.length > 1 ? ' · Change' : '')}
      select={collection.unlocked.length > 1 ? book : undefined} />
    <p>{h.security === 3 ? <>Secure both prep bonuses and win the finale for a <b>Perfect heist</b> with {cards[h.signature].title}.</> :
      collection.unlocked.length === signatures.length
      ? 'Best clear with this signature · ' + (levels[(collection.clears[h.signature] ?? 0) - 1] ?? 'None yet')
      : 'Your signature is in every opening hand. Keep one new loot card as a future signature, even after a loss.'}</p>
    {h.attempt > 1 && <>
      <h3>First job</h3>
      <div className="segments">
        {(['warehouse', 'lab'] as const).map(j => <button key={j} onClick={() => choose(j)}
          aria-pressed={j === h.job}>{jobNames[j]}</button>)}
      </div>
    </>}
    {maxSecurity(collection) > 1 && <details className="heistSettings">
      <summary>Security {levels[h.security - 1]} · {h.security === 1 ? 'Standard finale' : rules[h.rule].title}</summary>
      <label>Security
        <select value={h.security} onChange={e => change(Number(e.target.value) as Security, h.rule)}>
          <option value={1}>I · Medium</option><option value={2}>II · Medium + ice</option>
          {maxSecurity(collection) > 2 && <option value={3}>III · Hard finale</option>}
        </select>
      </label>
      {h.security >= 2 && <label>Headquarters
        <select value={h.rule} onChange={e => change(h.security, e.target.value as Rule)}>
          {Object.entries(rules).map(([id, r]) => <option key={id} value={id}>{r.title}</option>)}
        </select>
      </label>}
    </details>}
    <SecurityRule h={h} />
  </>
}

export function HeistScreen({ match, frame }: { match?: Brief; frame: SessionFrame }) {
  const { profile, nav, conn } = frame
  const c = profile.heist
  const [signature, select] = useState(() => {
    if (c.unlocked.length < signatures.length) return c.unlocked.at(-1)!
    const mastery = (id: string) => c.perfect.includes(id) ? 4 : c.clears[id] ?? 0
    return [...c.unlocked].reverse().sort((a, b) => mastery(a) - mastery(b))[0]
  })
  const [security, level] = useState(maxSecurity(c))
  const [rule, setRule] = useState(nextRule(c.attempts + 1))
  const [first, choose] = useState<Prep>('warehouse')
  const [reward, pick] = useState<string>()
  const [book, showBook] = useState(false)
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [])

  const previous = match?.heist
  const done = !!match && ended(match)
  const resume = !!match && !match.winner
  const options = !previous ? [] : done ? souvenirs(c, previous) :
    match.winner === 'runner' ? offers(previous) : []
  const picked = reward && options.includes(reward) ? reward :
    previous?.bonus && !done ? options.at(-1) : options.find(id => !c.unlocked.includes(id)) ?? options[0]
  const h = !previous ? firstHeist(c.unlocked.includes(signature) ? signature : 'jailbreak',
    Math.min(security, maxSecurity(c)) as Security, rule, first, c.attempts + 1)
    : done || resume ? previous : nextHeist(previous, picked)
  const deck = heistDeck(h)
  const banked = done ? bank(c, match, picked) : c
  const unlock = maxSecurity(banked) > maxSecurity(c)
  const action = done ? picked ? 'Keep ' + cards[picked].title : 'Plan another heist' :
    (resume ? 'Resume ' : 'Enter ') + jobNames[h.job]

  function advance() {
    if (done) profile.setHeist(banked)
    else if (resume) nav.watch(match.id)
    else if (match) nav.solo({ heist: { previous: match.id, reward: picked } })
    else nav.solo({ heist: { signature: h.signature, security: h.security, rule, job: first, attempt: h.attempt } })
  }
  return <main className="heistSheet sheet">
    <header>
      <div>
        <small>Runner · Heist {two(h.attempt)} · Security {levels[h.security - 1]}</small>
        <h1>{done ? debrief(match) : 'Jinteki heist'}</h1>
      </div>
      <button aria-haspopup="dialog" onClick={() => showBook(true)}>
        <Glyph name="deck" /> Signatures {c.unlocked.length}/{signatures.length}
      </button>
    </header>
    {!previous && h.attempt === 1 && <p>Play as Zahya Sadeghi. Steal gear and scout Jinteki’s ice on two short jobs, then take your kit to Headquarters for a full game.</p>}
    <Route h={h} done={done} />
    <div className="heistGrid">
      <section>
        {!previous ? <Plan h={h} collection={c} choose={choose} book={() => showBook(true)}
          change={(s, r) => { level(s); setRule(r) }} />
        : options.length > 0 ? <>
          <small>{done ? 'Permanent unlock' : jobNames[previous.job] + ' · ' + debrief(match)}</small>
          <h2>{done ? 'Keep one signature' : 'Choose one loot card'}</h2>
          <p>{done ? 'Use this card in your opening hand on future heists.' :
            'Replace two copies of ' + (previous.loot.length ? 'Verbal Plasticity' : 'Side Hustle') +
            '. Your next hand includes this card and your signature.'}</p>
          {options.map(id => <HeistCard key={id} id={id} selected={id === picked} select={() => pick(id)}
            note={contacts[id] + (c.unlocked.includes(id) ? ' · Owned' : ' · New')} />)}
        </> : <>
          <small>{resume ? 'In progress' : debrief(match)}</small>
          <h2>Smuggler’s kit</h2>
          {!resume && <p>{done ? 'No new signatures this time.' : 'No loot from this job. You keep the ice you’ve identified.'}</p>}
          <Loadout h={h} />
        </>}
        {previous && !done && <Intel ids={h.intel} />}
      </section>
      <section>
        {done ? <>
          <small>Heist record</small>
          <h2>{jobNames[h.job]}</h2>
          <p>{h.job === 'hq' && match.winner === 'runner'
            ? (isPerfect(match) ? 'Secured both bonuses and cleared' : 'Cleared') +
              ' security ' + levels[h.security - 1] + ' with ' + cards[h.signature].title + '.'
            : match.reason + ' · Security ' + levels[h.security - 1] + '.'}</p>
          {unlock && <p><b>Security {levels[maxSecurity(banked) - 1]} unlocked.</b></p>}
          {picked && !c.unlocked.some(id => contacts[id] === contacts[picked]) &&
            <p>Keep {cards[picked].title} to add the {contacts[picked]} to your contacts.</p>}
          {h.attempt === 1 && <p>Next time, choose your first site. On both jobs, you can risk your loot for a third option.</p>}
        </> : <>
          <small>Job {h.stage} of 3 · {h.job === 'hq' ? 'Full game' : prepTurns + ' Runner turns'}</small>
          <h2>{jobNames[h.job]}</h2>
          <strong className="heistGoal"><LessonText>{goals[h.job]}</LessonText></strong>
          {h.security === 3 && h.caches === 2 && <p><b>Both bonuses secured. Win here for a Perfect heist.</b></p>}
          <JobDetails h={h} />
        </>}
        {!previous && <p className="heistSave">You can leave and resume. Rewind is off.</p>}
      </section>
    </div>
    <footer className="heistActions">
      <InspectDeck id="heist" deck={deck} />
      <button className="primary" disabled={!conn.online} onClick={advance}>{action}<Icon name="arrow" /></button>
    </footer>
    {book && <CollectionBook collection={c} signature={h.signature}
      choose={previous ? undefined : select} close={() => showBook(false)} />}
  </main>
}

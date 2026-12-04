import { useCardArt } from './cards/artwork.ts'
import { useRef, useState } from 'react'
import { cards } from '../catalog.ts'
import { Modal } from './shared.tsx'
import { beacon, contactIds, network, outpost, serverName, type Contact } from '../heist/contacts.ts'
import { contacts, dealSites, featuredSignature, jobNames, recruited, signatures,
  heistEdition, type Collection, type Prep } from '../heist/model.ts'
import { runnerFor } from '../heist/kits.ts'
import { CardLink, title } from './heistCards.tsx'
import { missionName } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'
import { CityScene } from './art/CityScene.tsx'
import './heistCity.css'

// Coordinates use the artwork's 900 × 600 viewBox. The contact, route and
// outpost are one place, from the first lead through permanent support.
export const districts = {
  courier: { x: 149, y: 144, path: 'M450 270 L351 225 L265 225 L149 144',
    district: 'Central Station', person: 'Nico', facility: 'Dispatch office', glyph: 'runner',
    voice: 'The night train takes parcels. It doesn’t ask who sent them.' },
  technician: { x: 752, y: 211, path: 'M450 270 L562 211 L752 211',
    district: 'Glass Gardens', person: 'Inez', facility: 'Workshop', glyph: 'rd',
    voice: 'Bring me the prototype. I can keep a bench warm for your crew.' },
  dockworker: { x: 144, y: 370, path: 'M450 270 L386 310 L221 310 L144 370',
    district: 'South Quay', person: 'Léo', facility: 'Freight locker', glyph: 'archives',
    voice: 'There’s room on the manifest for one more crate.' },
  fence: { x: 758, y: 408, path: 'M450 270 L551 324 L638 324 L758 408',
    district: 'Night Market', person: 'Sol', facility: 'Exchange', glyph: 'credits',
    voice: 'Someone in this market always wants what the Corp buried.' },
  journalist: { x: 521, y: 487, path: 'M450 270 L450 366 L521 420 L521 487',
    district: 'Radio Hill', person: 'Vera', facility: 'Pirate radio', glyph: 'sound',
    voice: 'Give me something I can put on the air. The city will hear it.' },
} as const

export const districtKits = (id: Contact) => signatures.filter(card => contacts[card] === network[id].name)

export function districtInfo(c: Collection, id: Contact) {
  const pair = districtKits(id)
  const missing = pair.filter(card => !c.unlocked.includes(card))
  const loan = c.favors?.[id] !== undefined
  const live = outpost(c, id)
  const joined = recruited(c, id)
  const full = beacon(c, id)
  const status = full ? 'Full crew' : live ? 'Outpost' : loan ? 'Loan' : joined ? 'Contact' : missing.length === 1 ? '1/2 kits' : 'Unknown'
  return { pair, missing, live, loan, joined, full, status }
}

type Plan = (signature: string, invite?: Contact, job?: Prep, sponsor?: Contact) => void
export function City({ c, attempt, plan }: { c: Collection; attempt: number; plan?: Plan }) {
  const cardArt = useCardArt()
  const [home, showHome] = useState(!c.attempts && !!plan)
  const starter = runnerFor({ edition: heistEdition, runner: 'criminal' })
  const signature = featuredSignature(c)
  const sites = dealSites(c.attempts + 1, signature, 3, c.citySeed)
  const offer = (id: Contact) => sites.find(site => id === 'journalist' ? site.audit : districtInfo(c, id).missing.includes(site.loot))
  const ready = (id: Contact) => recruited(c, id) && !outpost(c, id)
  const [pick, select] = useState<Contact>(() =>
    contactIds.find(ready) ?? contactIds.find(id => offer(id)?.job === sites[0].job && !recruited(c, id)) ??
    contactIds.find(id => offer(id) && !recruited(c, id)) ??
    contactIds.find(id => outpost(c, id) && !beacon(c, id)) ?? contactIds[0])
  const spec = network[pick], place = districts[pick]
  const { pair, missing, joined, loan, live, full, status } = districtInfo(c, pick)
  const crew = c.crews?.[pick] ?? []
  const site = offer(pick)
  const next = site?.job
  // The open route is public and stable. Show when the next lead is due,
  // even when the current deal cannot unlock this district.
  const later = !joined && !site && (c.citySeed !== undefined || !c.attempts || pick === 'journalist') &&
    Array.from({ length: 12 }, (_, i) => c.attempts + 2 + i)
    .find(attempt => dealSites(attempt, signature, 3, c.citySeed).some(s => pick === 'journalist' ? s.audit : missing.includes(s.loot)))
  const job = pick === 'journalist' ? 'Audit trail' : jobNames[spec.job]
  const hit = pick === 'journalist' ? 'Steal the project, then finish both breaches.' :
    'Trash the upgrade in ' + serverName(spec.target) + ' and finish the job.'
  const goal = live ? 'Borrow ' + title(spec.card) + ' on any route. Only one lender supplies each heist.' :
    loan ? 'Earn the bonus with ' + (crew.length ? 'a different Runner' : 'two Runners') + ' to open the ' + place.facility.toLowerCase() + '.' :
    joined ? hit : pick === 'journalist' ? 'Publish a stolen project on the Audit trail to meet Vera.' :
      missing.length === 1 ? 'Keep ' + title(missing[0]) + ' at debrief to meet ' + place.person + '.' :
      'Keep both signatures to meet ' + place.person + '. You can keep one per heist.'
  const count = contactIds.filter(id => outpost(c, id)).length
  const lit = contactIds.filter(id => beacon(c, id)).length
  // Light up the painted streets themselves. Each local mask expands as
  // the district goes from a cold lead to a contact to a staffed outpost.
  const light = ['radial-gradient(ellipse 24% 32% at 50% 46%, black 25%, transparent 100%)']
  for (const id of contactIds) {
    const district = districts[id], info = districtInfo(c, id)
    if (!info.joined) continue
    const size = info.full ? 42 : info.live ? 33 : info.loan ? 24 : 19
    light.push('radial-gradient(ellipse ' + size + '% ' + size * 1.4 + '% at ' +
      district.x / 9 + '% ' + district.y / 6 + '%, black 24%, transparent 100%)')
  }
  const [visiting, visit] = useState(false)
  const inspector = useRef<HTMLDivElement>(null)
  const story = home ? <div className="cityStory cityFirst">
    <div className="welcomeRunner">
      <span style={{ backgroundImage: 'url(' + cardArt(cards[starter.identity].art) + ')' }} />
      <div><small>Your first Runner · Criminal</small><h2>Zahya Sadeghi</h2></div>
    </div>
    <p>{starter.summary}</p>
    <ol>
      <li><b>Raid three sites.</b> Complete a job to add its loot to your deck. Lose a job and move on. A flatline ends the heist.</li>
      <li><b>Play the finale.</b> Steal 7 agenda points before the Corp scores 7.</li>
      <li><b>Debrief.</b> Recruit Loup, win or lose. Keep one new loot card to start future heists with it.</li>
    </ol>
    <p className="cityOffer">Select a district to see how to recruit its contact.</p>
  </div> : (
    <div className="cityStory" aria-live="polite">
      <small>{place.district} · {status}</small>
      <h2>{place.person} <span>· {spec.name}</span></h2>
      <p className="cityQuote">“{place.voice}”</p>
      {!joined && pair.length > 0 && <div className="cityPair">{pair.map(id =>
        <span key={id} data-have={c.unlocked.includes(id)}><Glyph name={c.unlocked.includes(id) ? 'check' : 'lock'} /> {title(id)}</span>)}</div>}
      {joined && <div className="cityCrew">
        <strong>{place.facility} · {live ? full ? 'Full crew' : 'Open' : crew.length + '/2 Runners'}</strong>
        <div>{crew.slice(0, 3).map(r => <span key={r} data-have>
          <Glyph name="check" />{runnerFor({ edition: heistEdition, runner: r }).title}</span>)}</div>
      </div>}
      <p>{goal}</p>
      {live && !full && <p className="cityOffer">Earn the bonus with a third Runner to light the district beacon.</p>}
      <CardLink id={spec.stock} note={joined ? 'Sideboard · Any route' : 'Recruit for sideboard'} />
      {joined && <CardLink id={spec.card} note={loan ? 'Loan available' : 'Bonus unlocks'} />}
      {!joined && <p className="cityOffer">{site ?
        (pick === 'journalist' ? missionName(site) : title(site.loot) + ' · ' + missionName(site)) +
          (c.attempts === 0 && site.job !== 'warehouse' ? ' after Warehouse' : ' on the next route') :
        later ? 'Next opportunity · Heist ' + later : 'Unavailable on the next route.'}</p>}
      {plan && joined && <button className="cityPlan" onClick={() => plan(signature, pick, spec.job)}>
        Invite {place.person} · {job} <Glyph name="arrow" /></button>}
      {plan && joined && live && <button className="bare" onClick={() => plan(signature, undefined, undefined, pick)}>
        Borrow on open route <Glyph name="arrow" /></button>}
      {plan && !joined && site && <button className="cityPlan" onClick={() => plan(signature, undefined, next)}>
        {c.attempts === 0 && site.job !== 'warehouse' ? 'Start at Warehouse' : 'Plan via ' + missionName(site)} <Glyph name="arrow" /></button>}
    </div>
  )
  return <section className="city" aria-label="City network">
    <div className="cityMap" data-light={attempt % 2 ? 'dawn' : 'dusk'} role="group" aria-label="New Angeles districts">
      <CityScene district="safehouse" attempt={attempt} light={light.join(', ')} />
      <div className="citySky"><small>New Angeles</small><span>{count} / {contactIds.length} outposts{count === contactIds.length && ' · ' + lit + '/' + contactIds.length + ' beacons'}</span></div>
      <svg className="cityLines" aria-hidden="true" viewBox="0 0 900 600" preserveAspectRatio="none">
        {contactIds.map(id => {
          const place = districts[id], info = districtInfo(c, id)
          return <g key={id} data-state={info.status}>
            <path className="cityShadow" d={place.path} />
            <path className="cityWire" d={place.path} />
            {info.live && <circle className="cityLight" cx={place.x} cy={place.y} r={54} />}
            {info.full && <g className="cityBeacon" transform={'translate(' + place.x + ' ' + place.y + ')'}>
              <circle r="63" /><circle r="72" />
            </g>}
          </g>
        })}
      </svg>
      {c.attempts || !plan ? <span className="cityHub"><Glyph name="heist" /> Safehouse</span> :
        <button className="cityHub" aria-label="Safehouse · First heist" aria-pressed={home}
        onClick={() => { showHome(true); if (!inspector.current?.getClientRects().length) visit(true) }}>
        <Glyph name="heist" /> Safehouse
        </button>}
      {contactIds.map(id => {
        const d = districts[id], info = districtInfo(c, id)
        return <button key={id} className="cityPin" style={{ left: d.x / 9 + '%', top: d.y / 6 + '%' }}
          aria-label={d.district + ' · ' + network[id].name + ' · ' + info.status}
          aria-pressed={!home && pick === id} data-state={info.status}
          onClick={() => {
            showHome(false)
            select(id)
            // Compact maps use a contact sheet instead of a permanent sidebar.
            if (!inspector.current?.getClientRects().length) visit(true)
          }}>
          <span><Glyph name={d.glyph} /></span>
          <b>{d.district}</b><small>{info.status}</small>
        </button>
      })}
    </div>
    <div ref={inspector} className="cityInspector">{story}</div>
    <button className="cityVisit" aria-haspopup="dialog" onClick={() => visit(true)}>
      {home ? <span><strong>First heist · Zahya</strong><span>Raid three sites, then play to 7. Recruit Loup, win or lose.</span></span> :
        <span><strong>{place.person} · {spec.name}</strong><span>{goal}</span></span>}<Glyph name="arrow" />
    </button>
    {visiting && <Modal label={home ? 'First heist' : place.district} close={() => visit(false)}>{story}</Modal>}
  </section>
}

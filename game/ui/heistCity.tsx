import { raidServer } from './table/raidGoals.ts'
import { runnerKitFor } from '../heist/kits.ts'
import { useRef, useState } from 'react'
import { Modal } from './shared.tsx'
import { beacon, contactIds, network, outpost, type Contact } from '../heist/contacts.ts'
import { contacts, dealSites, featuredSignature, jobNames, recruited, signatures,
  type Collection, type Prep } from '../heist/model.ts'
import { Readout } from './table/Readout.tsx'
import { HeistTips } from './heistTips.tsx'
import { CardLink, HeistDetails, useHeistText } from './heistCards.tsx'
import { invitationHelp, loanHelp, missionName, outpostHelp } from './heistContracts.tsx'
import { Glyph } from './icons.tsx'
import { CityScene } from './art/CityScene.tsx'
import './heistCity.css'

// Coordinates use the artwork's 900 × 600 viewBox. The contact, route and
// outpost are one place, from the first lead through permanent support.
export const districts = {
  courier: { x: 149, y: 144, path: 'M450 270 L351 225 L265 225 L149 144',
    district: 'Central Station', person: network.courier.person, facility: 'Dispatch office', glyph: 'runner',
    voice: 'The night train takes parcels. It doesn’t ask who sent them.' },
  technician: { x: 752, y: 211, path: 'M450 270 L562 211 L752 211',
    district: 'Glass Gardens', person: network.technician.person, facility: 'Workshop', glyph: 'rd',
    voice: 'Bring me the prototype. I can keep a bench warm for your crew.' },
  dockworker: { x: 144, y: 370, path: 'M450 270 L386 310 L221 310 L144 370',
    district: 'South Quay', person: network.dockworker.person, facility: 'Freight locker', glyph: 'archives',
    voice: 'There’s room on the manifest for one more crate.' },
  fence: { x: 758, y: 408, path: 'M450 270 L551 324 L638 324 L758 408',
    district: 'Night Market', person: network.fence.person, facility: 'Exchange', glyph: 'credits',
    voice: 'Someone in this market always wants what the Corp buried.' },
  journalist: { x: 521, y: 487, path: 'M450 270 L450 366 L521 420 L521 487',
    district: 'Radio Hill', person: network.journalist.person, facility: 'Pirate radio', glyph: 'sound',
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
  const status = full ? 'Full crew' : live ? 'Outpost' : loan ? 'Loan' : joined ? 'Contact' : missing.length === 1 ? '1/2' : 'Unknown'
  return { pair, missing, live, loan, joined, full, status }
}

type Plan = (signature: string, invite?: Contact, job?: Prep, sponsor?: Contact) => void
export function City({ c, attempt, plan }: { c: Collection; attempt: number; plan?: Plan }) {
  const { t, phrase, kitName } = useHeistText()
  const signature = featuredSignature(c)
  const sites = dealSites(c.attempts + 1, signature, 3, c.citySeed)
  const offer = (id: Contact) => sites.find(site => id === 'journalist' ? site.audit : districtInfo(c, id).missing.includes(site.loot))
  const ready = (id: Contact) => recruited(c, id) && !outpost(c, id)
  const [pick, select] = useState<Contact>(() =>
    contactIds.find(id => offer(id) && districtInfo(c, id).missing.length === 1) ??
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
  const hit = pick === 'journalist' ? t('Steal the project, then finish both breaches.') :
    t('Trash the upgrade in {server} and finish the job.', { server: raidServer(spec.target, t) })
  const goal = live ? t(loanHelp) :
    loan ? t(crew.length ? 'Earn the bonus with a different Runner to borrow on any route.' : outpostHelp) :
    joined ? t(job) + ' · ' + hit : pick === 'journalist' ? t('Publish a stolen project on the Audit trail to meet Vera.') :
      missing.length === 1 ? t('Keep {kit} at debrief to meet {name}.', { kit: kitName(missing[0]), name: place.person }) :
      t('Keep both signatures to meet {name}. You can keep one per heist.', { name: place.person })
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
  const [detail, inspect] = useState<string>()
  const inspector = useRef<HTMLDivElement>(null)
  const statusText = (status: string) => status === '1/2' ? '1/2 ' + t('signatures') : t(status)
  const planAction = (label: string, help: string, action: () => void, tip?: string) =>
    <div className="cityAction">
      <button className="cityPlan" data-heist-tip={tip} onClick={action}>{label} <Glyph name="arrow" /></button>
      <Readout className="bare" label={label} aria-label={t('Details') + ' · ' + label} help={help}><Glyph name="info" /></Readout>
    </div>
  const story = (
    <div className="cityStory" aria-live="polite">
      <small>{t(place.district)} · {statusText(status)}</small>
      <div className="cityTitle">
        <h2>{place.person} <span>· {t(spec.name)}</span></h2>
        {visiting && <HeistTips />}
      </div>
      <p className="cityQuote">“{t(place.voice)}”</p>
      {!joined && pair.length > 0 && <div className="cityPair">{pair.map(id =>
        <button key={id} className="bare" aria-haspopup="dialog" data-have={c.unlocked.includes(id)} onClick={() => inspect(id)}>
          <Glyph name={c.unlocked.includes(id) ? 'check' : 'lock'} /> {kitName(id)}
        </button>)}</div>}
      {joined && <CardLink id={spec.stock} note={t('Deck choice · Any heist')} />}
      {loan && <Readout className="bare cityCrew" label={t(place.facility)} help={<>
        {crew.length > 0 && <>{crew.map(r => runnerKitFor(r).title).join(' · ')}<br /></>}
        {t(outpostHelp)} {live && !full && t('Earn the bonus with a third Runner to light the district beacon.')}
      </>}>
        {t(place.facility)} · {live ? full ? t('Full crew') : phrase('Open', 'Facility open') : crew.length + '/2 ' + t('Runners')}
        <Glyph name="info" />
      </Readout>}
      <p>{goal}</p>
      <CardLink thumbnail id={joined ? spec.card : spec.stock}
        note={!joined ? t('Deck choice when {name} joins', { name: place.person })
          : t(!loan ? 'Bonus · Unlock loan' : live ? 'Loan · Any route' : 'Loan · By invitation')} />
      {!joined && plan && (!site || missing.length > 1 || !c.attempts) && <p className="cityOffer">{site ?
        kitName(site.loot) + ' · ' + t(missionName(site)) :
        later ? t('Next opportunity · Heist {n}', { n: later }) : t('Unavailable on the next route.')}</p>}
      {plan && live && planAction(t('Borrow without inviting'), t(loanHelp),
        () => plan(signature, undefined, undefined, pick), 'outpost')}
      {plan && joined && planAction(t('Invite') + ' ' + place.person + ' · ' + t(job),
        t(invitationHelp) + ' ' + hit + (loan && !live ? ' ' + t(loanHelp) : ''),
        () => plan(signature, pick, spec.job), live ? undefined : 'invite')}
      {plan && !joined && site && planAction(c.attempts === 0 && site.job !== 'warehouse' ? t('Start at Warehouse')
        : t('Preview route to {name}', { name: t(missionName(site)) }),
        t('Selects an entrance that reaches this site. You can change course. Any route counts.'),
        () => plan(signature, undefined, next))}
    </div>
  )
  return <section className="city" aria-label={t("City network")}>
    <div className="cityMap" data-light={attempt % 2 ? 'dawn' : 'dusk'} role="group" aria-label={t("New Angeles districts")}>
      <CityScene district="safehouse" attempt={attempt} light={light.join(', ')} />
      <div className="citySky"><small>{t('New Angeles')}</small><Readout className="bare" label={t('Outpost')} help={t(outpostHelp)}>{count} / {contactIds.length} {t('outposts')}{count === contactIds.length && ' · ' + lit + '/' + contactIds.length + ' ' + t('beacons')} <Glyph name="info" /></Readout></div>
      <svg className="cityLines" aria-hidden="true" viewBox="0 0 900 600" preserveAspectRatio="none">
        {contactIds.map(id => {
          const place = districts[id], info = districtInfo(c, id)
          return <g key={id} data-state={info.status}>
            <path className="cityShadow" d={place.path} />
            <path className="cityWire" d={place.path} />
            {id === pick && <path className="citySelection" d={place.path} pathLength="100" />}
            {info.live && <circle className="cityLight" cx={place.x} cy={place.y} r={54} />}
            {info.full && <g className="cityBeacon" transform={'translate(' + place.x + ' ' + place.y + ')'}>
              <circle r="63" /><circle r="72" />
            </g>}
          </g>
        })}
      </svg>
      <span className="cityHub"><Glyph name="heist" /> {t('Safehouse')}</span>
      {contactIds.map(id => {
        const d = districts[id], info = districtInfo(c, id)
        return <button key={id} className="cityPin" style={{ left: d.x / 9 + '%', top: d.y / 6 + '%' }}
          aria-label={t(d.district) + ' · ' + d.person + ' · ' + t(network[id].name) + ' · ' + statusText(info.status)}
          data-heist-tip={pick === id ? 'city' : undefined}
          aria-pressed={pick === id} data-state={info.status}
          onClick={() => {
            select(id)
            // Compact maps use a contact sheet instead of a permanent sidebar.
            if (!inspector.current?.getClientRects().length) visit(true)
          }}>
          <span><Glyph name={d.glyph} /></span>
          <b>{t(d.district)}</b><b className="pinName">{d.person}</b>
          <small>{info.status === '1/2' ? <>1/2 <span>{t('signatures')}</span></> : statusText(info.status)}</small>
        </button>
      })}
    </div>
    <div ref={inspector} className="cityInspector">{!visiting && story}</div>
    <button className="cityVisit" aria-haspopup="dialog" onClick={() => visit(true)}>
      <span><strong>{place.person} · {t(spec.name)}</strong><span>{goal}</span></span><Glyph name="arrow" />
    </button>
    {visiting && <Modal label={t(place.district)} close={() => visit(false)}>{story}</Modal>}
    {detail && <HeistDetails id={detail} unlock={detail} close={() => inspect(undefined)} />}
  </section>
}

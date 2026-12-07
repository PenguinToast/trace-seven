import { useLanguage } from './i18n/language.tsx'
import { useRef, useState, type ReactNode } from 'react'
import { cards } from '../catalog.ts'
import { contactIds, network, type Contact } from '../heist/contacts.ts'
import type { Faction } from '../heist/roster.ts'
import { kits } from '../heist/kits.ts'
import { contacts, dealSites, featuredSignature, recruited, signatures, type Collection, type Prep } from '../heist/model.ts'
import { useCardArt } from './cards/artwork.ts'
import { fullArt } from './cards/cardArt.ts'
import { CardLink, HeistDetails, useHeistText } from './heistCards.tsx'
import { districtInfo, districtKits, districts } from './heistCity.tsx'
import { contractGoal, missionName } from './heistContracts.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import { handoff } from './heistMotion.ts'
import { Modal } from './shared.tsx'
import './heistLoot.css'

const byContact = contactIds.flatMap(districtKits)

function ContactBook({ c, initial, preview, close }: {
  c: Collection; initial: Contact; preview: (id: string) => void; close: () => void
}) {
  const { t, kitName } = useHeistText()
  const [id, select] = useState(initial)
  const { pair, missing, status, joined, live, loan } = districtInfo(c, id)
  const place = districts[id], spec = network[id], clear = c.favors?.[id]
  const goal = !joined ? id === 'journalist' ? 'Publish the stolen project on the Audit trail to meet Vera.' :
    missing.length === 1 ? t('Keep {kit} at debrief to meet {name}.').replace('{kit}', kitName(missing[0])).replace('{name}', place.person) :
    t('Collect both kits to meet {name}. Keep one at each debrief, even after a loss.').replace('{name}', place.person) :
    !loan ? t('Invite {name} before your first raid. Finish the job with the bonus to unlock the loan.').replace('{name}', place.person) :
    live ? 'Outpost open. Borrow on any route.' :
    t(c.crews?.[id]?.length ? 'Earn the bonus with a different Runner to borrow on any route.' : 'Earn the bonus with two Runners to borrow on any route.')
  return <Modal label={t("City contacts")} close={close}>
    <small>{t('City contacts ·')} {Object.keys(c.favors ?? {}).length}/{contactIds.length} {t('loans')}</small>
    <div className="lootPeople" role="group" aria-label={t("Choose contact")}>
      {contactIds.map(person => <button key={person} onClick={() => select(person)} aria-pressed={id === person}
        data-joined={recruited(c, person) || undefined}>
        <Glyph name={districts[person].glyph} />{districts[person].person}
      </button>)}
    </div>
    <section className="lootContact" aria-live="polite">
      <small>{t(place.district)} · {pair.length && !joined ? (pair.length - missing.length) + '/' + pair.length + ' ' + t('kits') : t(status)}</small>
      <h2>{place.person} · {t(spec.name)}</h2>
      {!!pair.length && <div className="lootPair">{pair.map(kit =>
        <button key={kit} onClick={() => preview(kit)}>
          <Glyph name={c.unlocked.includes(kit) ? 'check' : 'lock'} />{kitName(kit)}<Glyph name="chevron" />
        </button>)}</div>}
      <p>{t(goal)}</p>
      <div className="lootBonus">
        <small>{t('Bonus')}{clear ? ' · ' + t('Cleared') + ' ' + levels[clear - 1] : ''}</small>
        {contractGoal(id, t)}
      </div>
      <div className="lootPair">
        <CardLink id={spec.stock} note={joined ? 'Sideboard · Any route' : 'Recruit for sideboard'} />
        <CardLink id={spec.card} note={!loan ? 'Locked loan' : live ? 'Loan · Any route' : 'Loan · By invitation'} />
      </div>
    </section>
  </Modal>
}

export function KitTile({ id, caption, label, mark, team, locked, selected, onClick }: {
  id: string; caption: string; label: string; mark?: ReactNode; team?: Faction; locked: boolean; selected: boolean; onClick: () => void
}) {
  const { t } = useLanguage()
  const art = useCardArt()(cards[id].art)
  return <button aria-pressed={selected} data-locked={locked || undefined} data-team={team} aria-label={t(label)} onClick={onClick}>
    <span className="lootCrop" style={{ backgroundImage: 'url(' + art + ')' }} />
    {mark && <span className="lootMark">{mark}</span>}
    <strong>{caption}</strong>
  </button>
}

export function KitGallery({ id, header, status, footer, plan, children, mastery, migrated }: {
  id: string; header: ReactNode; status: string; footer: ReactNode; children: ReactNode; mastery?: boolean; migrated?: boolean
  plan?: { label: string; choose: () => void } | false
}) {
  const { t, card: localize, kitName } = useHeistText()
  const thumbnail = useCardArt()(cards[id].art)
  const face = useRef<HTMLImageElement>(null)
  const [reading, inspect] = useState(false)
  return <div className="lootGallery" data-mastery={mastery || undefined}>
    <header>{header}</header>
    <div className="lootShelf" role="group" aria-label={t(mastery ? 'Preview Runner signatures' : 'Preview signature kits')}>
      {children}
    </div>
    <button className="bare lootStage" aria-label={t('Inspect {card} and support cards').replace('{card}', localize(cards[id]).title)}
      aria-haspopup="dialog" onClick={() => inspect(true)}>
      {/* The shelf has already loaded this print. Keep it visible while the large file decodes. */}
      <img ref={face} key={id} src={fullArt(thumbnail)} style={{ backgroundImage: 'url(' + thumbnail + ')' }}
        draggable="false" alt="" />
      <span><Glyph name="search" />{t('Inspect kit')}</span>
    </button>
    <section className="lootInfo" aria-live="polite">
      <div key={id}>
        <small>{t(status)}</small>
        <h2>{kitName(id)}</h2>
        <p>{t(kits[id].plan)}</p>
      </div>
    </section>
    <footer>
      {footer}
      {plan && <button className="primary" onClick={() => {
        handoff(face.current, thumbnail, 'signature')
        plan.choose()
      }}>{t(plan.label)}<Glyph name="arrow" /></button>}
    </footer>
    {migrated && <p>{t('Your unlocks and records carry over to these kits.')}</p>}
    {reading && <HeistDetails id={id} unlock={id} close={() => inspect(false)} />}
  </div>
}

export function LootGallery({ c, signature, migrated, planning, choose, track }: {
  c: Collection; signature: string; migrated: boolean; planning: boolean; choose?: (id: string) => void
  track?: (job: Prep) => void
}) {
  const { t, card: localize, kitName } = useHeistText()
  const [id, select] = useState(() => signatures.includes(signature) ? signature : featuredSignature(c))
  const [visiting, visit] = useState(false)
  const owned = c.unlocked.includes(id)
  const site = !owned && track && dealSites(c.attempts + 1, signature, 3, c.citySeed).find(s => s.loot === id)
  const contact = contactIds.find(key => network[key].name === contacts[id])!
  const record = (kit: string) => {
    const clear = c.clears[kit]
    return !c.unlocked.includes(kit) ? t('Locked') : !clear ? t('Available') :
      t('Cleared') + ' ' + levels[clear - 1] + (c.perfect.includes(kit) ? ' · ' + t('Perfect heist') : '')
  }
  return <>
    <KitGallery id={id} migrated={migrated} status={record(id) + (!c.clears[id] ? ' · ' + t(contacts[id]) : '')}
      plan={owned && choose && { label: planning ? 'Use this kit' : 'Plan with kit', choose: () => choose(id) }}
      header={<>
        <small>{t('Shared kits')}<span> · {c.unlocked.length}/{signatures.length}</span></small>
        <button className="bare" aria-haspopup="dialog" onClick={() => visit(true)}>
          <Glyph name="account" />{t('Contacts ·')} {contactIds.filter(key => recruited(c, key)).length}/{contactIds.length}<Glyph name="chevron" />
        </button>
      </>}
      footer={site ? <>
        <span><b>{t(missionName(site))}</b> {t('· Keep at debrief')}</span>
        <button className="primary" onClick={() => track(site.job)}>{t('Show route')}<Glyph name="arrow" /></button>
      </> : <span>{t(!owned ? 'Keep this loot at debrief, even after a loss.' :
        !choose && id === signature ? 'Your current signature' :
        !choose ? 'Available next heist' : 'Starts in hand')}</span>}>
      {byContact.map(kit => {
        const locked = !c.unlocked.includes(kit), clear = c.clears[kit]
        const mark = locked ? <Glyph name="lock" /> :
          clear && <>{c.perfect.includes(kit) && <Glyph name="star" />}{levels[clear - 1]}</>
        return <KitTile key={kit} id={kit} caption={kitName(kit)} label={localize(cards[kit]).title + ' · ' + record(kit)}
          mark={mark} locked={locked} selected={kit === id} onClick={() => select(kit)} />
      })}
    </KitGallery>
    {visiting && <ContactBook c={c} initial={contact} preview={kit => { select(kit); visit(false) }} close={() => visit(false)} />}
  </>
}

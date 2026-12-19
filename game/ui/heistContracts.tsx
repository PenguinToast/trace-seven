import { display } from './i18n/slots.ts'
import { LessonContent } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'
import { raidServer } from './table/raidGoals.ts'
import { catalogKey, type Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { Select } from './Select.tsx'
import { useState, type ReactNode } from 'react'
import { changeLender } from '../heist/kits.ts'
import { Modal } from './shared.tsx'
import { network, contactIds, beacon, chooseLender, lenders, outpost, type Contact } from '../heist/contacts.ts'
import { contacts, dealSites, jobNames, missionName, recruited, raid, raidCount, type Collection, type Heist, type Site, type Central } from '../heist/model.ts'
import { auditCredits } from '../heist/rules.ts'
import { responseFor } from '../heist/response.ts'
import { CardLink, goals, useHeistText } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'

export { missionName }
export const missionGoal = (site: Site) => site.audit ? 'Breach HQ and R&D.' : goals[site.job]

// Legacy jobs and the finale have no site. Keep the canonical keys so
// LessonText and plain labels can each localize their own presentation.
export function currentMission(h: Heist) {
  const site = raid(h)
  return { site, name: site ? missionName(site) : jobNames[h.job], goal: site ? missionGoal(site) : goals[h.job] }
}

export const contractSite = (id: Contact) => id === 'journalist' ? 'Audit trail' : jobNames[network[id].job]
export function invitationEffect(id: Contact, naturalAudit: boolean, t: Translate) {
  const { person: name, target } = network[id]
  if (id === 'journalist') return naturalAudit
    ? t('With {name}, selling the agenda also counts for her bonus.', { name })
    : t('{name} replaces the {site} with the Audit trail.', { name, site: t(jobNames.evidence) })
  return t('{name} swaps Server 1’s agenda for an {server} upgrade.', { name, server: raidServer(target, t) })
}
export const contractTask = (id: Contact, t: Translate) => id === 'journalist'
  ? t('Steal the original agenda before you finish breaching HQ and R&D.')
  : t('Trash the upgrade in {server} before finishing the job.', { server: raidServer(network[id].target, t) })

export const bonusText = (site: Site, t: Translate) => site.contract ? contractTask(site.contract, t)
  : site.audit ? contractTask('journalist', t)
  : site.job === 'vault' || site.job === 'sluice' ? t('Steal the agenda in Server 1. That breach counts toward the job.')
  : t('Steal the agenda in Server 1 before finishing the job.')

export const payloadText = (payload: Heist['payload'], t: Translate) => payload === 'sell'
  ? t('Sold · +{n}₡ at Headquarters', { n: auditCredits }) : payload === 'publish'
  ? t('Published · 1 bad publicity at Headquarters') : t('Sell for +{n}₡ or publish for 1 bad publicity', { n: auditCredits })

export function watchText(server: string, t: Translate) {
  return t('Breach {server} in two different raids to move Server 1’s starting ice to {server} in the finale. Server 1 starts open.', { server: display(server) })
}

export function Response({ h, scouted, planning }: { h: Heist; scouted?: Central[]; planning?: boolean }) {
  const { t } = useLanguage()
  const r = responseFor(h, scouted)
  if (!r) return null
  const central = raidServer(r.target, t)
  const noResponse = h.job === 'hq' || (h.stage === raidCount(h) && !r.first)
  const active = !r.triggered && !noResponse
  const status = r.triggered ? t('Ice diverted to {server}', { server: central }) : noResponse ? t('No response')
    : t('{server} watched · {n}/2 raids', { server: central, n: r.first ? 1 : 0 })
  const detail = r.triggered ? t('Server 1 starts open. Its ice moves to the outermost position protecting {server}.', { server: central })
    : noResponse ? t('Server 1 keeps its ice.') : watchText(central, t)
  if (planning) return <Readout className="routeChip watchChip" label={status} localizedLabel help={detail}
    data-heist-tip={active ? 'watch' : undefined} data-heist-value={r.target} data-triggered={r.triggered || undefined}>
    <Glyph name="watch" />{status}<Glyph name="info" />
  </Readout>
  return <div className="raidWatch" data-triggered={r.triggered || undefined}>
    <Glyph name="corp" /><span><b><LessonContent>{status}</LessonContent></b> · <LessonContent>{detail}</LessonContent></span>
  </div>
}

export function contractGoal(id: Contact, t: Translate) {
  const spec = network[id]
  return id === 'journalist' ? t('Audit trail · Steal the agenda and breach HQ and R&D.')
    : t(jobNames[spec.job]) + ' · ' + t('Trash the upgrade in {server}.', { server: raidServer(spec.target, t) })
}

export const invitationHelp = 'Invite one contact to change the bonus at their site. You can still skip it.'
export const loanHelp = 'Use a contact’s card for this heist. In Deck, choose Swap one. You can have one lender at a time.'
export const outpostHelp = 'Earn the bonus with two different Runners to borrow without an invitation.'

function LoanCard({ id, note }: { id: string; note: string }) {
  const { t, kitName } = useHeistText()
  return <div className="loanCard">
    <CardLink thumbnail id={id} note={note} />
    <Readout className="loanInfo" label="Loan" aria-label={t('Loan') + ' · ' + kitName(id)} help={loanHelp}>
      <Glyph name="info" />
    </Readout>
  </div>
}

// The same bonus earns a prize for this heist and builds a permanent
// relationship. The prize itself depends on the route and is shown there.
export function ContactBonus({ c, id, facility, inDeck, prize }: {
  c: Collection; id: Contact; facility?: string; inDeck?: boolean; prize?: ReactNode
}) {
  const { t, runnerName } = useHeistText()
  const spec = network[id]
  const crew = c.crews?.[id] ?? []
  const earned = c.favors?.[id] !== undefined
  const open = outpost(c, id)
  const full = beacon(c, id)
  const progress = full ? t('Full crew') : (open ? t('Beacon') : t('Outpost')) + ' · ' + crew.length + (open ? '/3' : '/2')
  const loan = t(!earned ? 'Earn the bonus to borrow on future invites' : open ? 'Loan · Any route' : 'Loan · By invitation')
  return <div className="contactOffer contactBonus">
    <div className="contactHeading">
      <b>{prize ? spec.person : t(contractSite(id))} · {t('Bonus')}</b>
      {earned && <Readout className="bare cityCrew" label={progress} localizedLabel
        heading={facility && t(catalogKey(facility)) + ' · ' + progress} help={<>
          {crew.length > 0 && <>{crew.map(runnerName).join(' · ')}<br /></>}
          {t(open ? 'Outpost open. Borrow on any route.' : outpostHelp)} {open && t(full ? 'District beacon lit' : 'Earn the bonus with a third Runner to light the district beacon.')}
        </>}>
        {progress} <Glyph name="info" />
      </Readout>}
    </div>
    <span><LessonContent>{contractTask(id, t)}</LessonContent></span>
    {prize}
    <LoanCard id={spec.card} note={loan + (inDeck ? ' · ' + t('In deck') : '')} />
  </div>
}

type Invitation = { contact?: Contact; sponsor?: Contact }
type InviteProps = Invitation & {
  c: Collection; h: Heist; set: (choice: Invitation, sideboard?: string[]) => void
}

export function Invite({ c, h, contact, sponsor, set }: InviteProps) {
  const { t, kitName } = useHeistText()
  const [draft, pick] = useState<Invitation>()
  const available = contactIds.filter(id => recruited(c, id))
  if (!available.length || !c.attempts) return null
  const site = (id: Contact) => t(contractSite(id))
  const loan = h.lender && network[h.lender].card
  const offered = draft?.contact
  const choices = lenders(c, offered)
  const lender = chooseLender(c, offered, draft?.sponsor)
  const earned = offered && c.favors?.[offered] !== undefined
  const sideboard = draft && changeLender(h, lender)
  const close = () => pick(undefined)
  return <>
    <button className="raidInvite bare" data-heist-tip="contract" aria-haspopup="dialog"
      onClick={() => pick({ contact, sponsor })}>
      <Glyph name="account" />{t('Contact')}
      <strong>{contact ? network[contact].person + ' · ' + site(contact) : t('No invitation')}</strong>
      {loan && <span>{t(h.sideboard?.includes(loan) ? 'In deck' : 'Loan available')} · {kitName(loan)}</span>}
      <Glyph name="chevron" />
    </button>
    {draft && <Modal label={t('Choose contact')} close={close}>
      <section className="contactPlan">
        <h2>{t('Contacts')}</h2>
        <label>{t('Invite')}
          <Select value={offered ?? ''} onChange={e => pick({ ...draft, contact: available.find(id => id === e.target.value) })}>
            <option value="">{t('No invitation')}</option>
            {available.map(id => <option key={id} value={id}>{network[id].person} · {t(network[id].name)} · {site(id)}</option>)}
          </Select>
        </label>
        <p><LessonContent>{offered ? invitationEffect(offered, offered === 'journalist' &&
          dealSites(h.attempt, h.signature, 3, c.citySeed).some(site => site.audit), t) : t(invitationHelp)}</LessonContent></p>
        {offered && <div aria-live="polite">
          <ContactBonus c={c} id={offered} inDeck={lender === offered && sideboard?.includes(network[offered].card)} />
        </div>}
        {choices.some(id => outpost(c, id)) && <label>{t('Lender')}
          <Select value={lender ?? ''} onChange={e => pick({ ...draft, sponsor: choices.find(id => id === e.target.value) })}>
            {!earned && <option value="">{t('No loan')}</option>}
            {choices.map(id => <option key={id} value={id}>{network[id].person} · {kitName(network[id].card)}</option>)}
          </Select>
        </label>}
        {lender && lender !== offered && <LoanCard id={network[lender].card}
          note={t(sideboard?.includes(network[lender].card) ? 'In deck' : 'Loan available')} />}
        {sideboard && sideboard !== h.sideboard && <div className="contactOffer" role="status">
          <b>{t('Deck changes')}</b>
          {sideboard.map((id, i) => h.sideboard![i] !== id && <span key={i}>
            {i === 0 && t('In hand') + ' · '}{kitName(h.sideboard![i])} → {kitName(id)}
          </span>)}
        </div>}
        <button className="primary" onClick={() => { set(draft, sideboard); close() }}>{t('Apply')}</button>
      </section>
    </Modal>}
  </>
}

export function NewFavors({ c, next, partner }: { c: Collection; next: Collection; partner?: string }) {
  const { t, kitName } = useHeistText()
  const preview = partner && contactIds.find(id => network[id].name === contacts[partner])
  const changes = contactIds.map(id => {
    if (id === preview) return null
    const newly = !recruited(c, id) && recruited(next, id)
    const { name, card, stock } = network[id]
    const grade = next.favors?.[id]
    const unlock = c.favors?.[id] === undefined && grade !== undefined
    const upgraded = grade && grade > (c.favors?.[id] ?? 0)
    const opened = !outpost(c, id) && outpost(next, id)
    const joined = (next.crews?.[id]?.length ?? 0) > (c.crews?.[id]?.length ?? 0)
    const beacon = joined && next.crews?.[id]?.length === 3
    if (!newly && !unlock && !upgraded && !joined) return null
    return <div className="raidNewContact" role="status" key={id}>
      <b>{network[id].person} · {t(name)} · {beacon ? t('District beacon lit') : opened ? t('Outpost opened') : newly ? t('Recruited') : unlock ? t('Loan unlocked') : upgraded ? t('Cleared') + ' ' + levels[grade! - 1] : t('Crew expanded')}</b>
      {newly && <CardLink id={stock} note={t('Deck choice · Any heist')} />}
      {opened ? <span>{t('Borrow')} {kitName(card)} {t('on any route. Choose a lender when planning.')}</span> :
        unlock ? <span>{t('Invite next heist to borrow')} {kitName(card)}{t('. Earn the bonus with another Runner to open an outpost.')}</span>
        : newly ? <span><LessonContent>{t('Invite next heist for {goal}', { goal: display(contractGoal(id, t)) })}</LessonContent></span> : null}
    </div>
  })
  if (!preview || !partner) return changes

  // Keep the provisional recruit in one place as the player compares kits.
  // Only a completed pair receives the unlock animation.
  const { name, stock } = network[preview]
  const ready = recruited(next, preview)
  return <>{changes}
    <div className="kitContact" aria-live="polite">
      <div key={preview} className={ready ? 'raidNewContact' : 'kitPartner'}>
        <b>{network[preview].person} · {t(name)} · {ready ? t('Recruited') : '1/2 ' + t('signatures')}</b>
        <CardLink id={stock} note={t(ready ? 'Deck choice · Any heist' : 'Locked')} />
        <span>{ready ? <LessonContent>{t('Invite next heist for {goal}', { goal: display(contractGoal(preview, t)) })}</LessonContent>
          : t('Keep {card} in a later heist to recruit this contact.', { card: kitName(partner) })}</span>
      </div>
    </div>
  </>
}

import { raidServer } from './table/raidGoals.ts'
import type { Translate } from './i18n/messages.ts'
import { useLanguage } from './i18n/language.tsx'
import { Select } from './Select.tsx'
import { network, contactIds, lenders, outpost, theftTarget, type Contact } from '../heist/contacts.ts'
import { contacts, jobNames, recruited, raid, raidCount, type Collection, type Heist, type Site, type Central } from '../heist/model.ts'
import { auditCredits } from '../heist/rules.ts'
import { responseFor } from '../heist/response.ts'
import { CardLink, goals, useHeistText } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'

export const missionName = (site: Site) => site.audit ? 'Audit trail' : jobNames[site.job]
export const missionGoal = (site: Site) => site.audit ? 'Breach HQ and R&D.' : goals[site.job]

// Legacy jobs and the finale have no site. Keep the canonical keys so
// LessonText and plain labels can each localize their own presentation.
export function currentMission(h: Heist) {
  const site = raid(h)
  return { site, name: site ? missionName(site) : jobNames[h.job], goal: site ? missionGoal(site) : goals[h.job] }
}

export const bonusText = (site: Site, t: Translate) => site.audit ? t('Steal the project before finishing the central breaches.')
  : site.job === 'vault' || site.job === 'sluice' ? t('Steal the agenda in Server 1. That breach counts toward the job.')
  : theftTarget(site.contract) === 'remote1' ? t('Steal the agenda in Server 1 before finishing the job.')
  : t('Trash the upgrade in {server} before finishing the job.', { server: raidServer(theftTarget(site.contract), t) })

export const payloadText = (payload: Heist['payload'], t: Translate) => payload === 'sell'
  ? t('Sold · +{n}₡ at Headquarters', { n: auditCredits }) : payload === 'publish'
  ? t('Published · 1 bad publicity at Headquarters') : t('Sell for +{n}₡ or publish for 1 bad publicity', { n: auditCredits })

export function Response({ h, scouted }: { h: Heist; scouted?: Central[] }) {
  const { t } = useLanguage()
  const r = responseFor(h, scouted)
  if (!r) return null
  const central = raidServer(r.target, t)
  const noResponse = h.job === 'hq' || (h.stage === raidCount(h) && !r.first)
  const status = r.triggered ? t('Diverted') : noResponse ? t('No response')
    : t('{server} breaches · {n} raids', { server: central, n: r.first ? '1/2' : '0/2' })
  return <div className="raidWatch" data-triggered={r.triggered || undefined}>
    <Glyph name="corp" /><span><b>{status}</b> · {r.triggered
      ? t('Server 1 starts open. Its guard moves to the outside of {server}.', { server: central })
      : t(noResponse ? 'Server 1 keeps its guard.'
      : 'At 2, Server 1’s guard moves here.')}</span>
  </div>
}

export function contractGoal(id: Contact, t: Translate) {
  const spec = network[id]
  return id === 'journalist' ? t('Audit trail · Steal the project and breach both centrals.')
    : t(jobNames[spec.job]) + ' · ' + t('Trash the upgrade in {server}.', { server: raidServer(spec.target, t) })
}

export function Invite({ c, contact, lender, set, setLender }: {
  c: Collection; contact?: Contact; lender?: Contact; set: (id?: Contact) => void; setLender: (id?: Contact) => void
}) {
  const { t, kitName } = useHeistText()
  const available = contactIds.filter(id => recruited(c, id))
  if (!available.length || !c.attempts) return null
  const choices = lenders(c, contact)
  const hasOutpost = choices.some(id => outpost(c, id))
  const earned = contact && c.favors?.[contact] !== undefined
  return <div className="raidInvite">
    <label>{t('Contact')}
      <Select value={contact ?? ''} onChange={e => set(available.find(id => id === e.target.value))}>
        <option value="">{t('Open route')}</option>
        {available.map(id => <option key={id} value={id}>{t(network[id].name)} · {t(id === 'journalist' ? 'Audit trail' : jobNames[network[id].job])}</option>)}
      </Select>
    </label>
    {hasOutpost && <label>{t('Lender')}
      <Select value={lender ?? ''} onChange={e => setLender(choices.find(id => id === e.target.value))}>
        {!earned && <option value="">{t('No loan')}</option>}
        {choices.map(id => <option key={id} value={id}>{t(network[id].name)} · {kitName(network[id].card)}</option>)}
      </Select>
    </label>}
    {contact && (!earned || !hasOutpost) && <span>{t(earned ? 'Loan' : 'Bonus unlocks')} · <b>{kitName(network[contact].card)}</b></span>}
  </div>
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
      <b>{t(name)} · {beacon ? t('District beacon lit') : opened ? t('Outpost opened') : newly ? t('Recruited') : unlock ? t('Loan unlocked') : upgraded ? t('Cleared') + ' ' + levels[grade! - 1] : t('Crew expanded')}</b>
      {newly && <CardLink id={stock} note={t('New sideboard card · Any route')} />}
      {opened ? <span>{t('Borrow')} {kitName(card)} {t('on any route. Choose a lender when planning.')}</span> :
        unlock ? <span>{t('Invite next heist to borrow')} {kitName(card)}{t('. Earn the bonus with another Runner to open an outpost.')}</span>
        : newly ? <span>{t('Invite next heist for')} {contractGoal(id, t)}</span> : null}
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
        <b>{t(name)} · {t(ready ? 'Recruited' : '1/2 kits')}</b>
        <CardLink id={stock} note={t(ready ? 'New sideboard card' : 'Locked sideboard card')} />
        <span>{ready ? t('Invite next heist for {goal}', { goal: contractGoal(preview, t) })
          : t('Keep {card} in a later heist to recruit this contact.', { card: kitName(partner) })}</span>
      </div>
    </div>
  </>
}

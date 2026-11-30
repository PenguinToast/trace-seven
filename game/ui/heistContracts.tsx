import { Select } from './Select.tsx'
import { network, contactIds, serverName, theftTarget, type Contact } from '../heist/contacts.ts'
import { jobNames, recruited, type Collection, type Heist, type Site, type Central } from '../heist/model.ts'
import { auditCredits } from '../heist/rules.ts'
import { responseFor } from '../heist/response.ts'
import { CardLink, goals, title } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'

export const missionName = (site: Site) => site.audit ? 'Audit trail' : jobNames[site.job]
export const missionGoal = (site: Site) => site.audit ? 'Breach HQ and R&D.' : goals[site.job]
export const bonusText = (site: Site) => site.audit ? 'Steal the project before finishing the central breaches.'
  : theftTarget(site.contract) === 'remote1' ? 'Steal the agenda in Server 1 before finishing the job.'
  : 'Trash the upgrade in ' + serverName(theftTarget(site.contract)) + ' before finishing the job.'

export const payloadText = (payload: Heist['payload']) => payload === 'sell'
  ? 'Sold · +' + auditCredits + '₡ at Headquarters' : payload === 'publish'
  ? 'Published · 1 bad publicity at Headquarters' : 'Sell for +' + auditCredits + '₡ or publish for 1 bad publicity'

export function Response({ h, scouted }: { h: Heist; scouted?: Central[] }) {
  const r = responseFor(h, scouted)
  if (!r) return null
  const central = serverName(r.target)
  const status = r.triggered ? 'Diverted' : h.job === 'hq' || (h.stage === 2 && !r.first) ? 'No response'
    : r.first ? 'One raid flagged' : 'Watching ' + central
  return <div className="raidWatch" data-triggered={r.triggered || undefined}>
    <Glyph name="corp" /><span><b>{status}</b> · {r.triggered
      ? 'Server 1 starts unguarded. Its ice moves outside ' + central + '.'
      : status === 'No response' ? 'Server 1 keeps its guard.'
      : 'Breach ' + central + ' in both raids to draw the guard off Server 1 at Headquarters.'}</span>
  </div>
}

function contractGoal(id: Contact) {
  const spec = network[id]
  return id === 'journalist' ? 'Audit trail · Steal the project and breach both centrals.'
    : jobNames[spec.job] + ' · Trash the upgrade in ' + serverName(spec.target) + '.'
}

export function Invite({ c, contact, set }: { c: Collection; contact?: Contact; set: (id?: Contact) => void }) {
  const available = contactIds.filter(id => recruited(c, id))
  if (!available.length || !c.attempts) return null
  const earned = contact && c.favors?.[contact] !== undefined
  return <div className="raidInvite">
    <label>Contact
      <Select value={contact ?? ''} onChange={e => set(available.find(id => id === e.target.value))}>
        <option value="">Open route</option>
        {available.map(id => <option key={id} value={id}>{network[id].name} · {id === 'journalist' ? 'Audit trail' : jobNames[network[id].job]}</option>)}
      </Select>
    </label>
    {contact && <span>{earned ? 'Loan' : 'Bonus unlocks'} · <b>{title(network[contact].card)}</b></span>}
  </div>
}

export function ContactStatus({ c, id }: { c: Collection; id: Contact }) {
  const ready = recruited(c, id), grade = c.favors?.[id]
  const spec = network[id]
  return <div className="raidContact">
    <span>{!ready ? id === 'journalist' ? 'Publish the Audit trail to recruit.' : 'Collect both kits to invite.'
      : grade === undefined ? 'Invited · Earn the bonus to unlock this loan.'
      : grade === 0 ? 'Loan unlocked · Win with the bonus to earn a clear.'
      : 'Loan unlocked · Cleared ' + levels[grade - 1]}</span>
    <span>{contractGoal(id)}</span>
    <CardLink id={spec.card} note={grade !== undefined ? 'Loan' : 'Locked loan'} />
  </div>
}

export function NewFavors({ c, next }: { c: Collection; next: Collection }) {
  return contactIds.map(id => {
    const newly = !recruited(c, id) && recruited(next, id)
    const grade = next.favors?.[id]
    const unlock = c.favors?.[id] === undefined && grade !== undefined
    const upgraded = grade && grade > (c.favors?.[id] ?? 0)
    if (!newly && !unlock && !upgraded) return null
    const { name, card } = network[id]
    return <div className="raidNewContact" role="status" key={id}>
      <b>{name} · {newly ? 'Recruited' : unlock ? 'Loan unlocked' : 'Cleared ' + levels[grade! - 1]}</b>
      {unlock ? <span>Invite next heist to add {title(card)} to your sideboard choices.</span>
        : newly ? <span>Invite next heist for {contractGoal(id)}</span> : null}
    </div>
  })
}

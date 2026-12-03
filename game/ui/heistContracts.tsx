import { Select } from './Select.tsx'
import { network, contactIds, lenders, outpost, serverName, theftTarget, type Contact } from '../heist/contacts.ts'
import { jobNames, recruited, raidCount, type Collection, type Heist, type Site, type Central } from '../heist/model.ts'
import { auditCredits } from '../heist/rules.ts'
import { responseFor } from '../heist/response.ts'
import { CardLink, goals, title } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'

export const missionName = (site: Site) => site.audit ? 'Audit trail' : jobNames[site.job]
export const missionGoal = (site: Site) => site.audit ? 'Breach HQ and R&D.' : goals[site.job]
export const bonusText = (site: Site) => site.audit ? 'Steal the project before finishing the central breaches.'
  : site.job === 'vault' || site.job === 'sluice' ? 'Steal the agenda in Server 1. That breach counts toward the job.'
  : theftTarget(site.contract) === 'remote1' ? 'Steal the agenda in Server 1 before finishing the job.'
  : 'Trash the upgrade in ' + serverName(theftTarget(site.contract)) + ' before finishing the job.'

export const payloadText = (payload: Heist['payload']) => payload === 'sell'
  ? 'Sold · +' + auditCredits + '₡ at Headquarters' : payload === 'publish'
  ? 'Published · 1 bad publicity at Headquarters' : 'Sell for +' + auditCredits + '₡ or publish for 1 bad publicity'

export function Response({ h, scouted }: { h: Heist; scouted?: Central[] }) {
  const r = responseFor(h, scouted)
  if (!r) return null
  const central = serverName(r.target)
  const status = r.triggered ? 'Diverted' : h.job === 'hq' || (h.stage === raidCount(h) && !r.first) ? 'No response'
    : central + ' breaches · ' + (r.first ? '1/2' : '0/2') + ' raids'
  return <div className="raidWatch" data-triggered={r.triggered || undefined}>
    <Glyph name="corp" /><span><b>{status}</b> · {r.triggered
      ? 'Server 1 starts open. Its guard moves to the outside of ' + central + '.'
      : status === 'No response' ? 'Server 1 keeps its guard.'
      : 'At 2, Server 1’s guard moves here.'}</span>
  </div>
}

function contractGoal(id: Contact) {
  const spec = network[id]
  return id === 'journalist' ? 'Audit trail · Steal the project and breach both centrals.'
    : jobNames[spec.job] + ' · Trash the upgrade in ' + serverName(spec.target) + '.'
}

export function Invite({ c, contact, lender, set, setLender }: {
  c: Collection; contact?: Contact; lender?: Contact; set: (id?: Contact) => void; setLender: (id?: Contact) => void
}) {
  const available = contactIds.filter(id => recruited(c, id))
  if (!available.length || !c.attempts) return null
  const choices = lenders(c, contact)
  const hasOutpost = choices.some(id => outpost(c, id))
  const earned = contact && c.favors?.[contact] !== undefined
  return <div className="raidInvite">
    <label>Contact
      <Select value={contact ?? ''} onChange={e => set(available.find(id => id === e.target.value))}>
        <option value="">Open route</option>
        {available.map(id => <option key={id} value={id}>{network[id].name} · {id === 'journalist' ? 'Audit trail' : jobNames[network[id].job]}</option>)}
      </Select>
    </label>
    {hasOutpost && <label>Lender
      <Select value={lender ?? ''} onChange={e => setLender(choices.find(id => id === e.target.value))}>
        {!earned && <option value="">No loan</option>}
        {choices.map(id => <option key={id} value={id}>{network[id].name} · {title(network[id].card)}</option>)}
      </Select>
    </label>}
    {contact && (!earned || !hasOutpost) && <span>{earned ? 'Loan' : 'Bonus unlocks'} · <b>{title(network[contact].card)}</b></span>}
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
    {grade !== undefined && <span>{outpost(c, id) ? 'Outpost open · Borrow on any route.' :
      'Outpost · ' + (c.crews?.[id]?.length ?? 0) + '/2 different Runners earned the bonus.'}</span>}
    <CardLink id={spec.stock} note={ready ? 'Sideboard · Any route' : 'Recruit for sideboard'} />
    <CardLink id={spec.card} note={grade !== undefined ? 'Loan' : 'Locked loan'} />
  </div>
}

export function NewFavors({ c, next }: { c: Collection; next: Collection }) {
  return contactIds.map(id => {
    const newly = !recruited(c, id) && recruited(next, id)
    const grade = next.favors?.[id]
    const unlock = c.favors?.[id] === undefined && grade !== undefined
    const upgraded = grade && grade > (c.favors?.[id] ?? 0)
    const opened = !outpost(c, id) && outpost(next, id)
    const joined = (next.crews?.[id]?.length ?? 0) > (c.crews?.[id]?.length ?? 0)
    const beacon = joined && next.crews?.[id]?.length === 3
    if (!newly && !unlock && !upgraded && !joined) return null
    const { name, card } = network[id]
    return <div className="raidNewContact" role="status" key={id}>
      <b>{name} · {beacon ? 'District beacon lit' : opened ? 'Outpost opened' : newly ? 'Recruited' : unlock ? 'Loan unlocked' : upgraded ? 'Cleared ' + levels[grade! - 1] : 'Crew expanded'}</b>
      {newly && <CardLink id={network[id].stock} note="New sideboard card · Any route" />}
      {opened ? <span>Borrow {title(card)} on any route. Choose a lender when planning.</span> :
        unlock ? <span>Invite next heist to borrow {title(card)}. Earn the bonus with another Runner to open an outpost.</span>
        : newly ? <span>Invite next heist for {contractGoal(id)}</span> : null}
    </div>
  })
}

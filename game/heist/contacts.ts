import type { Collection, Heist, RunnerKey, Security, Site } from './model.ts'

export const network = {
  courier: { name: 'Courier', person: 'Nico', job: 'warehouse', target: 'rd', card: 'virtuoso', stock: 'always_have_a_backup_plan' },
  technician: { name: 'Technician', person: 'Inez', job: 'lab', target: 'hq', card: 'window_of_opportunity', stock: 'rejig' },
  dockworker: { name: 'Dockworker', person: 'Léo', job: 'relay', target: 'archives', card: 'pennyshaver', stock: 'maintenance_access' },
  fence: { name: 'Fence', person: 'Sol', job: 'lab', target: 'archives', card: 'eye_for_an_eye', stock: 'spec_work' },
  journalist: { name: 'Journalist', person: 'Vera', job: 'evidence', target: 'remote1', card: 'solidarity_badge', stock: 'take_a_dive' },
} as const
export type Contact = keyof typeof network
export const contactIds = Object.keys(network) as Contact[]
export const isContact = (id: unknown): id is Contact => typeof id === 'string' && Object.hasOwn(network, id)
export const theftTarget = (id?: Contact) => id ? network[id].target : 'remote1'
export const serverName = (id: string) =>
  id === 'rd' ? 'R&D' : id === 'hq' ? 'HQ' : id === 'archives' ? 'Archives' : 'Server 1'

// An invitation changes a job, never its loot or the stock of systems.
// If the job wasn't dealt, use the final slot for the contract.
export function invite(sites: Site[], id: Contact): Site[] {
  const { job } = network[id]
  const slot = sites.find(s => s.job === job) ?? sites.at(-1)
  return sites.map(s => {
    if (s !== slot) return s
    const { audit, ...site } = s
    return { ...site, job, contract: id, ...(id === 'journalist' && { audit: true as const }) }
  })
}

export type Favors = Partial<Record<Contact, 0 | Security>>
export type Crews = Partial<Record<Contact, RunnerKey[]>>

// A second distinct Runner opens the district's outpost. Only one contact
// lends a card, even when an outpost is supporting someone else's contract.
export const beacon = (c: Collection, id: Contact) => (c.crews?.[id]?.length ?? 0) >= 3
export const outpost = (c: Collection, id: Contact) => (c.crews?.[id]?.length ?? 0) >= 2
export function lenders(c: Collection, invited?: Contact) {
  return contactIds.filter(id => c.favors?.[id] !== undefined && (id === invited || outpost(c, id)))
}
export function chooseLender(c: Collection, invited?: Contact, requested?: Contact) {
  const eligible = lenders(c, invited)
  return requested && eligible.includes(requested) ? requested :
    invited && eligible.includes(invited) ? invited : undefined
}

// Zero means the loan is earned. A positive number is the highest tier
// won with the contract bonus. A later flatline never erases either.
export function earnFavors(c: Collection, h: Heist, win: boolean) {
  const favors = { ...c.favors }
  const crews = { ...c.crews }
  for (const site of h.sites ?? []) {
    if (site.result !== 'stolen') continue
    const id = site.contract ?? (site.audit && h.payload === 'publish' ? 'journalist' : undefined)
    if (!id) continue
    const runner = h.runner ?? 'criminal'
    const crew = crews[id] ?? []
    if (!crew.includes(runner)) crews[id] = [...crew, runner]
    const level = win ? h.security : 0
    if (level > (favors[id] ?? -1)) favors[id] = level
  }
  return { ...(Object.keys(favors).length && { favors }), ...(Object.keys(crews).length && { crews }) }
}

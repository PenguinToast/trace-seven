import { winCondition } from '../outcomes.ts'
import { availableRunners, creditRaids, guestGoals, legacyUnlocks, mastered, mastery, runnerIds, stockLevel, validLegacy, validRaidWins, type RunnerKey, type RaidWins } from './roster.ts'
import { corps, divisions, divisionFor, type Division, type CorpKey, type IceClass, type Profile } from './plans.ts'
import { legacySystemIds, systemPool, type System } from './systems.ts'
import { dealSeed, shuffler } from './deal.ts'
import { districtFor, districts, nextChoices, routeChoices, routePosition } from './routes.ts'
import type { Brief } from '../protocol.ts'

import { contactIds, earnFavors, invite, isContact, network, type Contact, type Favors, type Crews } from './contacts.ts'

export const prepJobs = ['warehouse', 'lab', 'relay', 'evidence', 'exchange', 'vault'] as const
export const landmarks = ['switchyard', 'skyhook', 'sluice'] as const
export type Landmark = typeof landmarks[number]
export type Prep = typeof prepJobs[number] | Landmark
export type Site = { job: Prep; system: System; loot: string; trial?: string; grid?: IceClass; audit?: true; contract?: Contact; result?: 'off' | 'stolen' | 'lost' | 'scored' }
export type Job = Prep | 'hq'
export type Security = 1 | 2 | 3 | 4
export const validSecurity = (n: unknown): n is Security => n === 1 || n === 2 || n === 3 || n === 4
export type Rule = 'subsidy' | 'surveillance'
export type Central = 'hq' | 'rd'
export const heistEdition = 23
export type RaidCount = 2 | 3
export { runnerIds, type RunnerKey } from './roster.ts'
const collectionEdition = 3
export type Heist = {
  edition?: 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20 | 21 | 22 | typeof heistEdition
  // 1 = first hit in raid one, late = first hit in raid two, 2 = diverted.
  response?: 1 | 'late' | 2
  payload?: 'sell' | 'publish'
  lender?: Contact
  suppliers?: Contact[]
  // Snapshot the banked collection when the heist starts. Historical
  // deals and standalone practice scenarios have the unrestricted pool.
  kitCount?: number
  guests?: RunnerKey[]
  sites?: Site[]
  runner?: RunnerKey
  corp?: CorpKey
  division?: Division
  sideboard?: string[]
  dossier?: Partial<Profile>
  gear?: string[]
  focus?: string
  scouts?: Partial<Record<Central, string | null>>
  attempt: number
  first: Prep
  stage: 1 | 2 | 3 | 4
  job: Job
  security: Security
  rule: Rule
  signature: string
  // The lead changes the guaranteed draw only. Records and the default
  // sideboard always belong to the starting signature.
  lead?: string
  caches: number
  loot: string[]
  intel: string[]
  bonusCard?: string
  bonus?: boolean
  systemScored?: boolean
}

export const usesRoster = (h: Pick<Heist, 'edition'>) => (h.edition ?? 1) >= 5
export const usesEquipment = (h: Pick<Heist, 'edition'>) => (h.edition ?? 1) >= 3
export const raidCount = (h: Pick<Heist, 'edition'>): RaidCount => (h.edition ?? 1) >= 16 ? 3 : 2

type LeadPool = Pick<Heist, 'edition' | 'signature' | 'loot' | 'lead'>
export const leadsFor = (h: LeadPool) => (h.edition ?? 1) >= 16 ? [h.signature, ...h.loot] : [h.signature]
export const leadFor = (h: LeadPool) => h.lead && leadsFor(h).includes(h.lead) ? h.lead : h.signature

// Loot is shuffled in this order. The first column maps older collections
// to current cards while active matches keep their original choices.
const signatureCards: [original: string, current: string, contact: string][] = [
  ['jailbreak', 'docklands_pass', 'Courier'],
  ['docklands_pass', 'wake_implant_v2a_jrj', 'Dockworker'],
  ['swift', 'swift', 'Dockworker'],
  ['bravado', 'pichacao', 'Fence'],
  ['boomerang', 'chisel', 'Fence'],
  ['tread_lightly', 'tsakhia_bankhar_gantulga', 'Technician'],
  ['conduit', 'conduit', 'Technician'],
  ['overclock', 'jeitinho', 'Courier'],
]
const replacements = Object.fromEntries(signatureCards.map(([old, id]) => [old, id]))
export const starterSignature = replacements.jailbreak
export const signatures = signatureCards.map(([, id]) => id)
export const totalKits = signatures.length + runnerIds.length
export const contacts = Object.fromEntries(signatureCards.map(([, id, name]) => [id, name]))
export const currentSignature = (h: Heist, id: string) => h.edition ? id : replacements[id]
export const jobNames = {
  warehouse: 'Warehouse', lab: 'Test lab', relay: 'Relay', evidence: 'Evidence room',
  exchange: 'Exchange', vault: 'Vault', switchyard: 'Switchyard', skyhook: 'Skyhook', sluice: 'Sluice', hq: 'Headquarters',
} as const satisfies Record<Job, string>
export const rules = {
  subsidy: { title: 'Subsidized Defense', text: 'The first piece of ice the Corp rezzes each turn costs 2 credits less.' },
  surveillance: { title: 'Surveillance', text: 'At the end of each Runner turn without a successful run, the Corp gains 2 credits.' },
} as const satisfies Record<Rule, { title: string; text: string }>
export const heistLevel = (h: Heist) => h.job === 'hq' && ((h.edition ?? 1) >= 7 || h.security >= 3) ? 2 : 1
export const nextRule = (attempt: number): Rule => attempt % 2 === 0 ? 'subsidy' : 'surveillance'

// Each site has its own rotating stock. A permanent unlock never dilutes
// the offers. The sites are disjoint so both can be previewed before entry.
const stock = {
  warehouse: ['docklands_pass', 'boomerang', 'bravado', 'swift'],
  lab: ['tread_lightly', 'conduit', 'overclock', 'jailbreak'],
}
function available(h: Heist) {
  if (h.job !== 'lab' && h.job !== 'warehouse') return []
  const ids = h.edition ? stock[h.job].map(id => replacements[id]) : stock[h.job]
  const pool = ids.filter(card => card !== h.signature)
  const start = (h.attempt - 1) % pool.length
  return [...pool.slice(start), ...pool.slice(0, start)]
}
function withBonus(h: Heist): Heist {
  return h.attempt > 1 && h.job !== 'hq' ? { ...h, bonusCard: available(h)[2] } : h
}
export function offers(h: Heist) {
  const site = raid(h)
  if (site) return site.trial ? [site.loot, site.trial] : [site.loot]
  const pair = available(h).slice(0, 2)
  return h.bonus && h.bonusCard ? [...pair, h.bonusCard] : pair
}
// Editions through five used a fixed pair of jobs. Keep their drafts and benchmarks intact.
export function firstHeist(signature: string, security: Security, rule: Rule, job: Prep, attempt: number): Heist {
  if (security === 4) security = 3
  return withBonus({ edition: 5, runner: 'criminal', corp: 'jinteki', signature, security, rule, job, attempt, first: job, stage: 1, caches: 0, loot: [], intel: [] })
}
// Public, stable even when reopening a briefing. Separate from the
// private Corp draw. Changing signature only replaces a duplicate offer.
export function dealSites(attempt: number, signature: string, raids: RaidCount = 3, citySeed?: number): Site[] {
  const shuffle = shuffler(Math.imul(attempt, 0x9e3779b9) + (citySeed ?? 0))
  const first = attempt === 1
  const jobs: Prep[] = first ? ['warehouse', 'lab', 'evidence', 'relay', 'exchange'] :
    shuffle(raids === 2 && attempt === 2 ? prepJobs.filter(job => job !== 'vault') : prepJobs)
  const region = districts[raids === 3 ? districtFor(attempt, citySeed) : 'river']
  if (region.landmark) jobs.splice(2 * region.row - 1, 0, region.landmark)
  const systems: System[] = first ? ['switchboard', 'index', 'salvage', 'perimeter', 'express'] :
    shuffle(raids === 3 ? systemPool(attempt) : legacySystemIds.filter(id => attempt > 4 || id !== 'probe'))
  // The two-raid benchmark still deals just the first three slots.
  function feature<T>(pool: T[], item: T) {
    const i = pool.indexOf(item)
    if (i < 3) return
    pool[i] = pool[2]
    pool[2] = item
  }
  if (raids === 2) {
    if (attempt === 2) {
      feature(jobs, 'exchange')
      feature(systems, 'express')
    } else if (attempt === 3) feature(jobs, 'vault')
    else if (attempt === 5) feature(jobs, 'evidence')
    else if (attempt === 6) feature(jobs, 'warehouse')
  }
  if (attempt === 6) {
    const i = jobs.indexOf('warehouse')
    const j = systems.indexOf('probe')
    systems[j] = systems[i]
    systems[i] = 'probe'
  }
  // Both feeds are public before the Corp is drawn. Introduce them
  // after the Warehouse tutorial, without changing the loot bag.
  const grid = !first && raids === 3 ? shuffle<IceClass>(['barrier', 'code gate', 'sentry']) : undefined
  // Deal from the same eight-card bag for three consecutive heists.
  // Only an already-owned starting card can be displaced, so nothing
  // still locked is starved even if the player changes kits every game.
  const group = Math.floor((attempt - 2) / 3)
  const bag = shuffler(Math.imul(group + 3, 0x63d83595) + (citySeed ?? 0))(signatures)
  // Introduce damage as a cost on the second heist, the alternate
  // win condition on the third. Keep the same bag across all three.
  if (raids === 3 && group === 0) bag.push(...bag.splice(bag.indexOf('jeitinho'), 1))
  const start = 3 * ((attempt - 2) % 3)
  const loot = first ? ['swift', 'conduit', 'pichacao', 'chisel', 'wake_implant_v2a_jrj', 'docklands_pass'] : [...bag.slice(start), ...bag.slice(0, start)]
  const count = raids === 2 ? 3 : jobs.length
  const gridStart = count - (region.row === 3 ? 3 : 2)
  const duplicate = loot.indexOf(signature)
  if (duplicate >= 0 && duplicate < count) loot[duplicate] = loot[count]
  // The bag controls coverage, not which bank or raid gets each card.
  const rewards = !first && raids === 3 ? shuffle(loot.slice(0, count)) : loot
  return jobs.slice(0, count).map((job, i) => ({
    job, system: systems[i], loot: rewards[i], ...(grid && i >= gridStart && { grid: grid[i - gridStart] }),
    ...(job === 'evidence' && attempt >= 5 && attempt % 2 === 1 && { audit: true as const }),
  }))
}

export function planHeist(signature: string, security: Security, career: Collection | number, first?: Prep, contact?: Contact, loan = false, raids: RaidCount = 3): Heist {
  const attempt = typeof career === 'number' ? career : career.attempts + 1
  const map = dealSites(attempt, signature, raids, typeof career === 'number' ? undefined : career.citySeed)
  const invited = attempt > 1 ? contact : undefined
  const sites = invited ? invite(map, invited) : map
  const job = sites[0].job
  const h: Heist = { edition: raids === 3 ? heistEdition : 15, sites, ...(invited && loan && { lender: invited }), runner: 'criminal', corp: 'jinteki', signature, security,
    rule: nextRule(attempt), job, attempt, first: job, stage: 1, caches: 0, loot: [], intel: [] }
  // Following the local route from this entrance reaches a Safehouse lead.
  // A central transfer is reachable from either entrance.
  const target = sites.find(s => s.job === first)
  if (!target) return h
  const entry = raids === 2 ? target : routeChoices(h).find(s => routePosition(h, s).bank === routePosition(h, target).bank)
  return entry ? { ...h, first: entry.job, job: entry.job } : h
}

export const raid = (h: Heist) => h.sites?.find(s => s.job === h.job)
export const missionName = (site: Site) => site.audit ? 'Audit trail' : jobNames[site.job]
export function jobName(h: Heist) {
  const site = raid(h)
  return site ? missionName(site) : jobNames[h.job]
}
// Both the invitation and the open route share the same public timetable.
// It is independent of the Corp seed. The first natural Audit (5) is quiet.
export const urgentAudit = (h: Pick<Heist, 'edition' | 'attempt'>, site?: Site) =>
  !!site?.audit && (h.edition ?? 1) >= 8 && h.attempt % 4 >= 2
export const trainingRaid = (h: Heist) => h.attempt === 1 && h.stage === 1
// Old saves paid out the entire first job without an exit decision.
export const automaticTheft = (h: Heist) => trainingRaid(h) && (h.edition ?? 1) < 9

export function nextHeist(h: Heist, reward?: string, focus = h.focus, destination?: Prep): Heist {
  const { bonus, bonusCard, systemScored, ...carry } = h
  if (h.sites) {
    const result: Site['result'] = !reward ? 'lost' : bonus || automaticTheft(h) ? 'stolen' : systemScored ? 'scored' : 'off'
    const sites = h.sites.map(site => site.job === h.job ? { ...site, result, loot: reward ?? site.loot } : site)
    if (h.job === 'relay') delete carry.gear
    const open = nextChoices(h)
    const next = open.find(s => s.job === destination) ?? open[0]
    return { ...carry, sites, stage: h.stage === 1 ? 2 : h.stage === 2 ? 3 : 4, job: h.stage < raidCount(h) ? next.job : 'hq',
      caches: h.caches + Number(result === 'stolen'), loot: reward ? [...h.loot, reward] : h.loot }
  }
  return withBonus({
    ...carry, ...(focus && { focus }), stage: h.stage === 1 ? 2 : 3,
    job: h.stage !== 1 ? 'hq' : h.job === 'warehouse' ? 'lab' : 'warehouse',
    caches: h.caches + Number(!!bonus && !!reward),
    loot: reward ? [...h.loot, reward] : h.loot,
  })
}
export function ended(m: Pick<Brief, 'heist' | 'winner' | 'winCondition' | 'reason'>) {
  return !!m.heist && !!m.winner &&
    (m.heist.job === 'hq' || winCondition(m) === 'flatline' || winCondition(m) === 'concession')
}

export function isPerfect(m: Pick<Brief, 'heist' | 'winner'>) {
  const h = m.heist
  return h?.job === 'hq' && m.winner === 'runner' && h.security >= 3 && h.caches === raidCount(h)
}

export type Collection = {
  edition?: 2 | typeof collectionEdition
  citySeed?: number
  legacy?: { crew: RunnerKey[]; stock: number }
  attempts: number
  unlocked: string[]
  clears: Partial<Record<string, Security>>
  perfect: string[]
  records?: Record<string, Security>
  raids?: RaidWins
  // Zero is a completed encounter. Wins retain the highest security cleared.
  opposition?: Partial<Record<Division, 0 | Security>>
  favors?: Favors
  crews?: Crews
}
export const emptyCollection: Collection = { edition: collectionEdition, attempts: 0, unlocked: [starterSignature], clears: {}, perfect: [] }
export function upgradeCollection(c: Collection): Collection {
  if (c.records) return c
  // Every pre-roster win was Zahya against Jinteki.
  const level = Math.max(0, ...Object.values(c.clears).map(n => n ?? 0))
  const records: Record<string, Security> = level ? { 'criminal/jinteki': level as Security } : {}
  if (c.edition) return { ...c, records }
  return {
    records, edition: 2, attempts: c.attempts,
    unlocked: c.unlocked.map(id => replacements[id]),
    clears: Object.fromEntries(Object.entries(c.clears).map(([id, level]) => [replacements[id], level])),
    perfect: c.perfect.map(id => replacements[id]),
  }
}
export function recruited(c: Collection, id: Contact) {
  return id === 'journalist' ? c.favors?.journalist !== undefined
    : c.unlocked.filter(card => contacts[card] === network[id].name).length === 2
}

// Fix the banked kit count and recruited contacts for the whole attempt.
// Only earned loot and the next raid can expand the choices mid-heist.
export function supplyFor(c: Collection): Pick<Heist, 'suppliers' | 'kitCount' | 'guests'> {
  const suppliers = contactIds.filter(id => recruited(c, id))
  const kitCount = stockLevel(c)
  return { kitCount, ...(suppliers.length && { suppliers }),
    ...(kitCount >= guestGoals.faction && { guests: mastered(c) }) }
}

export function maxSecurity(c: Collection): Security {
  return Math.min(4, 1 + Math.max(0, ...Object.values(c.clears).map(n => n ?? 0))) as Security
}
export function souvenirs(c: Collection, h: Heist) {
  return h.loot.map(id => currentSignature(h, id)).filter(id => signatures.includes(id) && !c.unlocked.includes(id))
}
export function bank(c: Collection, m: Pick<Brief, 'heist' | 'winner' | 'winCondition' | 'reason' | 'heistAbandoned'> & { id?: string }, card?: string): Collection {
  const h = m.heist
  if (!h || m.heistAbandoned || !ended(m) || h.attempt <= c.attempts) return c
  const options = souvenirs(c, h)
  if (card ? !options.includes(card) : options.length > 0) return c
  const signature = currentSignature(h, h.signature)
  const clears = { ...c.clears }
  if (h.job === 'hq' && m.winner === 'runner' && h.security > (clears[signature] ?? 0))
    clears[signature] = h.security
  // An active guest board can outlive the local save it was started from.
  const unlocked = [...new Set([...c.unlocked, ...(signatures.includes(signature) ? [signature] : []), ...(card ? [card] : [])])]
  const perfect = isPerfect(m) && !c.perfect.includes(signature) ? [...c.perfect, signature] : c.perfect
  const records = { ...upgradeCollection(c).records }
  const pair = (h.runner ?? 'criminal') + '/' + (h.corp ?? 'jinteki')
  if (h.job === 'hq' && m.winner === 'runner' && h.security > (records[pair] ?? 0))
    records[pair] = h.security
  const rival = divisionFor(h)
  const opposition = { ...c.opposition }
  const best = opposition[rival] ?? 0
  opposition[rival] = h.job === 'hq' && m.winner === 'runner' && h.security > best ? h.security : best
  const raids = creditRaids(c, h.runner ?? 'criminal', h.loot.length)
  const legacy = legacyUnlocks(c)
  const citySeed = c.citySeed ?? (m.id ? dealSeed(m.id) : undefined)
  return { edition: collectionEdition, attempts: h.attempt, unlocked, clears, perfect, records, opposition, ...(raids && { raids }),
    ...(citySeed !== undefined && { citySeed }), ...(legacy && { legacy }),
    ...earnFavors(c, h, h.job === 'hq' && m.winner === 'runner') }
}

export function validCollection(value: unknown): value is Collection {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const { edition, unlocked, attempts, clears, perfect, records, favors, crews, raids, opposition, citySeed, legacy } = value as Collection
  const earned = (id: string) => unlocked.includes(id) || (!!edition && Object.values(mastery).includes(id))
  const legal = edition ? signatures : Object.keys(replacements)
  return (edition === undefined || edition === 2 || edition === collectionEdition) &&
    Object.keys(value).length === (edition ? 5 : 4) + Number(records !== undefined) + Number(favors !== undefined) + Number(crews !== undefined) +
      Number(raids !== undefined) + Number(opposition !== undefined) + Number(citySeed !== undefined) + Number(legacy !== undefined) &&
    (citySeed === undefined || (edition === collectionEdition && attempts > 0 && Number.isInteger(citySeed) && citySeed >= 0 && citySeed <= 0xffffffff)) &&
    (opposition === undefined || (!!edition && !!opposition && typeof opposition === 'object' && !Array.isArray(opposition) &&
      Object.keys(opposition).length <= attempts && Object.entries(opposition).every(([id, n]) =>
        Object.hasOwn(divisions, id) && (n === 0 || validSecurity(n))))) &&
    (raids === undefined || (!!edition && validRaidWins(raids, attempts))) &&
    (favors === undefined || (!!edition && !!favors && typeof favors === 'object' && !Array.isArray(favors) &&
      Object.entries(favors).every(([id, n]) => isContact(id) && (n === 0 || validSecurity(n))))) &&
    (crews === undefined || (!!edition && !!crews && typeof crews === 'object' && !Array.isArray(crews) &&
      Object.entries(crews).every(([id, members]) => isContact(id) && favors?.[id] !== undefined &&
        Array.isArray(members) && members.length > 0 && members.length <= runnerIds.length &&
        new Set(members).size === members.length && members.every(runner => runnerIds.includes(runner))))) &&
    (records === undefined || (!!edition && !!records && typeof records === 'object' && !Array.isArray(records) &&
      Object.entries(records).every(([key, n]) =>
        runnerIds.some(r => key.startsWith(r + '/') && Object.hasOwn(corps, key.slice(r.length + 1))) &&
        validSecurity(n)))) &&
    Number.isSafeInteger(attempts) && attempts >= 0 &&
    Array.isArray(unlocked) && unlocked.includes(edition ? starterSignature : 'jailbreak') &&
    unlocked.length <= signatures.length && new Set(unlocked).size === unlocked.length &&
    unlocked.every(id => legal.includes(id)) && validLegacy(value as Collection) &&
    !!clears && typeof clears === 'object' && !Array.isArray(clears) &&
    Array.isArray(perfect) && new Set(perfect).size === perfect.length &&
    perfect.every(id => earned(id) && (clears[id] ?? 0) >= 3) &&
    Object.entries(clears).every(([id, n]) => earned(id) && validSecurity(n))
}

export function featuredSignature(c: Collection) {
  if (c.unlocked.length < signatures.length) return c.unlocked.at(-1)!
  // Prefer a signature with records still to earn. A Perfect III can
  // still earn an IV. When all are complete, rotate through the kits.
  const rank = (id: string) => (c.clears[id] ?? 0) + Number(c.perfect.includes(id))
  const remaining = [...c.unlocked].reverse().sort((a, b) => rank(a) - rank(b))
  return rank(remaining[0]) === 5 ? remaining[c.attempts % remaining.length] : remaining[0]
}

export function matchupClears(c: Collection, runner: RunnerKey, security: Security) {
  return Object.keys(corps).filter(corp => (c.records?.[runner + '/' + corp] ?? 0) >= security).length
}

// Only suggest a switch when another Runner has more matchups left
// at this security. The player cannot pick the other side of the table.
export function challenge(c: Collection, h: Pick<Heist, 'runner' | 'security'>) {
  const clears = (runner: RunnerKey) => matchupClears(c, runner, h.security)
  const eligible = availableRunners(c)
  const current = h.runner && eligible.includes(h.runner) ? h.runner : 'criminal'
  const best = eligible.reduce((a, b) => clears(b) < clears(a) ? b : a, current)
  return best === current ? undefined : { runner: best, cleared: clears(best) }
}

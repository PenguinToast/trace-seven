import { corps, type CorpKey, type Profile } from './plans.ts'
import type { Brief } from '../protocol.ts'

export type Prep = 'lab' | 'warehouse'
export type Job = Prep | 'hq'
export type Security = 1 | 2 | 3
export type Rule = 'subsidy' | 'surveillance'
export type Central = 'hq' | 'rd'
export const heistEdition = 5
export const runnerIds = ['criminal', 'anarch', 'shaper'] as const
export type RunnerKey = typeof runnerIds[number]
const collectionEdition = 2
export type Heist = {
  edition?: 2 | 3 | 4 | typeof heistEdition
  runner?: RunnerKey
  corp?: CorpKey
  sideboard?: string[]
  dossier?: Partial<Profile>
  gear?: string[]
  focus?: string
  scouts?: Partial<Record<Central, string | null>>
  attempt: number
  first: Prep
  stage: 1 | 2 | 3
  job: Job
  security: Security
  rule: Rule
  signature: string
  caches: number
  loot: string[]
  intel: string[]
  bonusCard?: string
  bonus?: boolean
}

export const usesEquipment = (h: Pick<Heist, 'edition'>) => (h.edition ?? 1) >= 3

const oldContacts: Record<string, string> = {
  jailbreak: 'Courier',
  docklands_pass: 'Dockworker', swift: 'Dockworker',
  bravado: 'Fence', boomerang: 'Fence',
  tread_lightly: 'Technician', conduit: 'Technician',
  overclock: 'Courier',
}
// Existing matches keep their original deck, loot and choices through
// headquarters. Convert the permanent collection, never an active board.
const replacements: Record<string, string> = {
  jailbreak: 'docklands_pass', docklands_pass: 'wake_implant_v2a_jrj',
  swift: 'swift', bravado: 'pichacao', boomerang: 'chisel',
  tread_lightly: 'tsakhia_bankhar_gantulga', conduit: 'conduit', overclock: 'jeitinho',
}
export const starterSignature = replacements.jailbreak
export const signatures = Object.values(replacements)
export const contacts = Object.fromEntries(Object.entries(oldContacts).map(([id, name]) => [replacements[id], name]))
export const currentSignature = (h: Heist, id: string) => h.edition ? id : replacements[id]
export const jobNames: Record<Job, string> = { warehouse: 'Warehouse', lab: 'Test lab', hq: 'Headquarters' }
export const rules: Record<Rule, { title: string; text: string }> = {
  subsidy: { title: 'Subsidized Defense', text: 'The first piece of ice the Corp rezzes each turn costs 2 credits less.' },
  surveillance: { title: 'Surveillance', text: 'At the end of each Runner turn without a successful run, the Corp gains 2 credits.' },
}
export const heistLevel = (h: Heist) => h.job === 'hq' && h.security === 3 ? 2 : 1
export const nextRule = (attempt: number): Rule => attempt % 2 === 0 ? 'subsidy' : 'surveillance'

// Each site has its own rotating stock. A permanent unlock never dilutes
// the offers. The sites are disjoint so both can be previewed before entry.
const stock: Record<Prep, string[]> = {
  warehouse: ['docklands_pass', 'boomerang', 'bravado', 'swift'],
  lab: ['tread_lightly', 'conduit', 'overclock', 'jailbreak'],
}
function available(h: Heist) {
  if (h.job === 'hq') return []
  const ids = h.edition ? stock[h.job].map(id => replacements[id]) : stock[h.job]
  const pool = ids.filter(card => card !== h.signature)
  const start = (h.attempt - 1) % pool.length
  return [...pool.slice(start), ...pool.slice(0, start)]
}
function withBonus(h: Heist): Heist {
  return h.attempt > 1 && h.job !== 'hq' ? { ...h, bonusCard: available(h)[2] } : h
}
export function offers(h: Heist) {
  const pair = available(h).slice(0, 2)
  return h.bonus && h.bonusCard ? [...pair, h.bonusCard] : pair
}
export function firstHeist(signature: string, security: Security, rule: Rule, job: Prep, attempt: number): Heist {
  return withBonus({ edition: heistEdition, runner: 'criminal', corp: 'jinteki', signature, security, rule, job, attempt, first: job, stage: 1, caches: 0, loot: [], intel: [] })
}
export function nextHeist(h: Heist, reward?: string, focus = h.focus): Heist {
  const { bonus, bonusCard, ...carry } = h
  return withBonus({
    ...carry, ...(focus && { focus }), stage: h.stage === 1 ? 2 : 3,
    job: h.stage !== 1 ? 'hq' : h.job === 'warehouse' ? 'lab' : 'warehouse',
    caches: h.caches + Number(!!bonus && !!reward),
    loot: reward ? [...h.loot, reward] : h.loot,
  })
}
export function ended(m: Pick<Brief, 'heist' | 'winner' | 'reason'>) {
  return !!m.heist && !!m.winner &&
    (m.heist.job === 'hq' || m.reason === 'Flatline' || m.reason === 'Concession')
}

export function isPerfect(m: Pick<Brief, 'heist' | 'winner'>) {
  const h = m.heist
  return h?.job === 'hq' && m.winner === 'runner' && h.security === 3 && h.caches === 2
}

export type Collection = {
  edition?: typeof collectionEdition
  attempts: number
  unlocked: string[]
  clears: Partial<Record<string, Security>>
  perfect: string[]
  records?: Record<string, Security>
}
export const emptyCollection: Collection = { edition: collectionEdition, attempts: 0, unlocked: [starterSignature], clears: {}, perfect: [] }
export function upgradeCollection(c: Collection): Collection {
  if (c.records) return c
  // Every pre-roster win was Zahya against Jinteki.
  const level = Math.max(0, ...Object.values(c.clears).map(n => n ?? 0))
  const records: Record<string, Security> = level ? { 'criminal/jinteki': level as Security } : {}
  if (c.edition) return { ...c, records }
  return {
    records, edition: collectionEdition, attempts: c.attempts,
    unlocked: c.unlocked.map(id => replacements[id]),
    clears: Object.fromEntries(Object.entries(c.clears).map(([id, level]) => [replacements[id], level])),
    perfect: c.perfect.map(id => replacements[id]),
  }
}
export function maxSecurity(c: Collection): Security {
  return Math.min(3, 1 + Math.max(0, ...Object.values(c.clears).map(n => n ?? 0))) as Security
}
export function souvenirs(c: Collection, h: Heist) {
  return h.loot.map(id => currentSignature(h, id)).filter(id => !c.unlocked.includes(id))
}
export function bank(c: Collection, m: Pick<Brief, 'heist' | 'winner' | 'reason'>, card?: string): Collection {
  const h = m.heist
  if (!h || !ended(m) || h.attempt <= c.attempts) return c
  const options = souvenirs(c, h)
  if (card ? !options.includes(card) : options.length > 0) return c
  const signature = currentSignature(h, h.signature)
  const clears = { ...c.clears }
  if (h.job === 'hq' && m.winner === 'runner' && h.security > (clears[signature] ?? 0))
    clears[signature] = h.security
  // An active guest board can outlive the local save it was started from.
  const unlocked = [...new Set([...c.unlocked, signature, ...(card ? [card] : [])])]
  const perfect = isPerfect(m) && !c.perfect.includes(signature) ? [...c.perfect, signature] : c.perfect
  const records = { ...upgradeCollection(c).records }
  const pair = (h.runner ?? 'criminal') + '/' + (h.corp ?? 'jinteki')
  if (h.job === 'hq' && m.winner === 'runner' && h.security > (records[pair] ?? 0))
    records[pair] = h.security
  return { edition: collectionEdition, attempts: h.attempt, unlocked, clears, perfect, records }
}

export function validCollection(value: unknown): value is Collection {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const { edition, unlocked, attempts, clears, perfect, records } = value as Collection
  const legal = edition ? signatures : Object.keys(oldContacts)
  return (edition === undefined || edition === collectionEdition) &&
    Object.keys(value).length === (edition ? 5 : 4) + Number(records !== undefined) &&
    (records === undefined || (!!edition && !!records && typeof records === 'object' && !Array.isArray(records) &&
      Object.entries(records).every(([key, n]) =>
        runnerIds.some(r => key.startsWith(r + '/') && Object.hasOwn(corps, key.slice(r.length + 1))) &&
        (n === 1 || n === 2 || n === 3)))) &&
    Number.isSafeInteger(attempts) && attempts >= 0 &&
    Array.isArray(unlocked) && unlocked.includes(edition ? starterSignature : 'jailbreak') &&
    unlocked.length <= signatures.length && new Set(unlocked).size === unlocked.length &&
    unlocked.every(id => legal.includes(id)) &&
    !!clears && typeof clears === 'object' && !Array.isArray(clears) &&
    Array.isArray(perfect) && new Set(perfect).size === perfect.length &&
    perfect.every(id => unlocked.includes(id) && clears[id] === 3) &&
    Object.entries(clears).every(([id, n]) => unlocked.includes(id) && (n === 1 || n === 2 || n === 3))
}

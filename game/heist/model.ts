import type { Brief } from '../protocol.ts'

export type Prep = 'lab' | 'warehouse'
export type Job = Prep | 'hq'
export type Security = 1 | 2 | 3
export type Rule = 'subsidy' | 'surveillance'
export type Heist = {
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

export const contacts: Record<string, string> = {
  jailbreak: 'Courier',
  docklands_pass: 'Dockworker', swift: 'Dockworker',
  bravado: 'Fence', boomerang: 'Fence',
  tread_lightly: 'Technician', conduit: 'Technician',
  overclock: 'Courier',
}
export const signatures = Object.keys(contacts)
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
  const pool = stock[h.job].filter(card => card !== h.signature)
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
  return withBonus({ signature, security, rule, job, attempt, first: job, stage: 1, caches: 0, loot: [], intel: [] })
}
export function nextHeist(h: Heist, reward?: string): Heist {
  const { bonus, bonusCard, ...carry } = h
  return withBonus({
    ...carry, stage: h.stage === 1 ? 2 : 3,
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
  attempts: number
  unlocked: string[]
  clears: Partial<Record<string, Security>>
  perfect: string[]
}
export const emptyCollection: Collection = { attempts: 0, unlocked: ['jailbreak'], clears: {}, perfect: [] }
export function maxSecurity(c: Collection): Security {
  return Math.min(3, 1 + Math.max(0, ...Object.values(c.clears).map(n => n ?? 0))) as Security
}
export function souvenirs(c: Collection, h: Heist) {
  return h.loot.filter(id => !c.unlocked.includes(id))
}
export function bank(c: Collection, m: Pick<Brief, 'heist' | 'winner' | 'reason'>, card?: string): Collection {
  const h = m.heist
  if (!h || !ended(m) || h.attempt <= c.attempts) return c
  const options = souvenirs(c, h)
  if (card ? !options.includes(card) : options.length > 0) return c
  const clears = { ...c.clears }
  if (h.job === 'hq' && m.winner === 'runner' && h.security > (clears[h.signature] ?? 0))
    clears[h.signature] = h.security
  // An active guest board can outlive the local save it was started from.
  const unlocked = [...new Set([...c.unlocked, h.signature, ...(card ? [card] : [])])]
  const perfect = isPerfect(m) && !c.perfect.includes(h.signature) ? [...c.perfect, h.signature] : c.perfect
  return { attempts: h.attempt, unlocked, clears, perfect }
}

export function validCollection(value: unknown): value is Collection {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const { unlocked, attempts, clears, perfect } = value as Collection
  return Object.keys(value).length === 4 &&
    Number.isSafeInteger(attempts) && attempts >= 0 &&
    Array.isArray(unlocked) && unlocked.includes('jailbreak') &&
    unlocked.length <= signatures.length && new Set(unlocked).size === unlocked.length &&
    unlocked.every(id => signatures.includes(id)) &&
    !!clears && typeof clears === 'object' && !Array.isArray(clears) &&
    Array.isArray(perfect) && new Set(perfect).size === perfect.length &&
    perfect.every(id => unlocked.includes(id) && clears[id] === 3) &&
    Object.entries(clears).every(([id, n]) => unlocked.includes(id) && (n === 1 || n === 2 || n === 3))
}

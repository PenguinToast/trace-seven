import { cards, type Card } from '../catalog.ts'
import firstPools from './cardPool2026.json' with { type: 'json' }

// IDs are permanent. Never repoint a version or regenerate its manifest
// from the current catalog. Public choices can be reconstructed even when
// the workshop grows or an old format rotates.
export const currentCardPool = 4
const lastUnversionedPool = 4
export const earlyMarketingPool = 3
type PublicGame = { readonly cardPoolVersion?: number; readonly publicFormat?: string }

function buildPool(manifest: typeof firstPools, version: number) {
  const membership = new Map<string, (typeof manifest.membership)[number]>()
  const all: Card[] = [],
    modern: Card[] = []
  for (const [id, index] of Object.entries(manifest.ordered)) {
    const entry = manifest.membership[index]
    if (entry.since > version) continue
    const card = cards[id]
    if (!card) throw Error('Missing design in saved card pool: ' + id)
    membership.set(id, entry)
    all.push(card)
    if (entry.since === 1) modern.push(card)
  }
  const subtypes = Object.entries(manifest.subtypes)
    .filter(([, since]) => since <= version)
    .map(([name]) => name)
    .sort()
  return Object.freeze({
    all: Object.freeze(all),
    modern: Object.freeze(modern),
    subtypes: Object.freeze(subtypes),
    has: (id: string) => membership.has(id),
    rootPrice: Math.max(...all.filter(c => c.type === 'asset' || c.type === 'upgrade').map(c => c.cost ?? 0)),
    defense(id: string, identity: string, format: string | undefined) {
      const entry = membership.get(id)
      if (!entry || (format ? !entry.formats.includes(format) : entry.since !== 1)) return false
      if (!manifest.fixedCorp.includes(identity)) return true
      return entry.formats.includes('starter') || entry.formats.includes('boosted')
    },
  })
}

const pools = new Map<number, ReturnType<typeof buildPool>>()
export function cardPool(g: PublicGame) {
  const version = g.cardPoolVersion ?? lastUnversionedPool
  let pool = pools.get(version)
  if (!pool) {
    if (!Number.isSafeInteger(version) || version < 1 || version > 4) throw Error('Unknown saved card pool: ' + version)
    pool = buildPool(firstPools, version)
    pools.set(version, pool)
  }
  return pool
}

export function publicPrints(g: PublicGame) {
  const pool = cardPool(g)
  return g.publicFormat === 'unlimited' ? pool.all : pool.modern
}

// Only a public build, previously saved pin, or an old naming decision
// can distinguish pre-Unlimited positions. Never infer from a private deck.
const knownBuilds = new Map([
  // Commit stamps and the corresponding clean local checkout IDs (version.ts).
  ['11c045eef836ec4e8db4e7fd97fc89ebd10143de', 1],
  ['ba723929a8466b20f636564f9c9ef539', 1],
  ['8ee41df8fdec87023468f67fe1e48be2', 2],
  ['42ec14d8dfa3d1da9c6913c5df14bdca', 3],
  ['454b6bca3de947386ef314343e7c70d83e7ce421', 2],
  ['da311698a83a831d8d80c3044e7d16499bbf0dee', 2],
  ['8cf0cfd5fe226d40f97f5ef63ac7bbab2df4c7a7', 3],
])
export function knownBuildPool(build?: string) {
  return knownBuilds.get(build?.split('-').at(-1) ?? '')
}
export function legacyCardPool(legacyPool?: number, build?: string) {
  return legacyPool ?? knownBuildPool(build) ?? lastUnversionedPool
}

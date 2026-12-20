import { cards, rebootIds, cardLegality, historicalFormat, type Card } from '../catalog.ts'
import firstPools from './cardPool2026.json' with { type: 'json' }
import { iceKinds, iceKinds2026 } from './gameplayMessages.ts'
import { currentCardPool, lastUnversionedPool } from './poolVersion.ts'
import { choosePrint, type Decision, type Piece } from './api.ts'
import { msg, type Message } from './messages.ts'

// IDs are permanent. Never repoint a version or regenerate its manifest
// from the current catalog. Public choices can be reconstructed even when
// the workshop grows or an old format rotates.
export { currentCardPool, lastUnversionedPool }
type PublicGame = { readonly cardPoolVersion: number; readonly publicFormat?: string }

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
    iceSubtypes: version < 5 ? iceKinds : iceKinds2026,
    has: (id: string) => membership.has(id),
    includesDesign: (id: string, format: string) => !!membership.get(id)?.formats.includes(format),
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
  const version = g.cardPoolVersion
  let pool = pools.get(version)
  if (!pool) {
    if (!Number.isSafeInteger(version) || version < 1 || version > currentCardPool) throw Error('Unknown saved card pool: ' + version)
    pool = buildPool(firstPools, version)
    pools.set(version, pool)
  }
  return scopedFormat(g.publicFormat) ? historicalPool(pool, g.publicFormat!, version) : pool
}

// Only a new edition scopes the menu. All legacy IDs keep their original
// ordering and memberships, including the old modern/Unlimited distinction.
type Pool = ReturnType<typeof buildPool>
const editions = new Map<string, Pool>()
const mixed = 'mixed:'
const rebootFormat = (format: string) => format.startsWith('history:reboot-')
const scopedFormat = (format?: string) => format?.startsWith('history:') || format?.startsWith(mixed)
function historicalPool(pool: Pool, format: string, version: number): Pool {
  const key = version + '/' + format
  const saved = editions.get(key)
  if (saved) return saved
  const crossPool = format.startsWith(mixed)
  const editionId = crossPool ? format.slice(mixed.length) : format
  const reboot = rebootFormat(editionId)
  if (!historicalFormat(editionId) || crossPool && !reboot || reboot && version < 8)
    throw Error('Unknown saved format: ' + format)
  // A mixed table uses the union of two public catalogs. Never derive
  // these options (or hidden defense windows) from the private decks.
  const eligible = (c: Card) => cardLegality(c, editionId) === 'legal'
  const all = Object.freeze([
    ...pool.all.filter(c => eligible(c) || crossPool && pool.includesDesign(c.id, 'unlimited')),
    ...(reboot ? [...rebootIds].map(id => cards[id]).filter(eligible) : []),
  ])
  const ids = new Set(all.map(c => c.id))
  const types = new Set(all.flatMap(c => c.subtypes))
  const edition = Object.freeze({
    ...pool, all,
    modern: Object.freeze(pool.modern.filter(c => ids.has(c.id))),
    subtypes: Object.freeze(reboot ? [...types].sort() : pool.subtypes.filter(type => types.has(type))),
    has: (id: string) => ids.has(id),
    includesDesign: (id: string, announced: string) => announced === format && ids.has(id),
    rootPrice: Math.max(0, ...all.filter(c => c.type === 'asset' || c.type === 'upgrade').map(c => c.cost ?? 0)),
    defense: (id: string, identity: string, announced: string | undefined) =>
      announced === format && ids.has(id) && !firstPools.fixedCorp.includes(identity),
  })
  editions.set(key, edition)
  return edition
}

// Agree on a shared edition by its ID. For mixed solo decks, never expose
// which historical cards are in either deck through the public menu.
export function soloCardFormat(corp: string, runner: string) {
  if (historicalFormat(corp) && corp === runner) return corp
  if (rebootFormat(corp) || rebootFormat(runner)) return mixed + (rebootFormat(corp) ? corp : runner)
  if (corp === 'unlimited' || runner === 'unlimited' || historicalFormat(corp) || historicalFormat(runner))
    return 'unlimited'
}

export function publicPrints(g: PublicGame) {
  const pool = cardPool(g)
  return g.publicFormat === 'unlimited' || scopedFormat(g.publicFormat) ? pool.all : pool.modern
}

// Choosing a title does not target any object in play. Use the public
// membership pinned to this match, never either player's actual list.
// Older choices were restricted to Runner cards other than identities.
function nameablePrints(g: PublicGame, historical = false) {
  const pool = cardPool(g)
  if (g.cardPoolVersion < 6)
    return (historical ? pool.all : publicPrints(g)).filter(c => c.side === 'runner' && c.type !== 'identity')
  const format = g.publicFormat ?? (historical ? 'unlimited' : 'open')
  return pool.all.filter(c => pool.includesDesign(c.id, format))
}

// Keep the eligible menu in its pinned order. The deciding seat can
// prioritize disclosed titles without changing or signing another offer.
export function nameCard(g: PublicGame, focus: Piece, naming: NonNullable<Decision['naming']>,
  { historical, exclude, prompt = msg('Name a card') }: { historical?: boolean; exclude?: string; prompt?: Message } = {}): Decision {
  const names = naming === 'agenda' ? publicPrints(g).filter(c => c.type === 'agenda') : nameablePrints(g, historical)
  const prints = exclude ? names.filter(c => c.id !== exclude) : names
  return { ...choosePrint.open({ side: focus.owner, prompt, prints, focus }), naming }
}

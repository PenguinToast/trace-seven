import reboot from './data/rebootPools.json' with { type: 'json' }
import history from './data/formatHistory.json' with { type: 'json' }

export type HistoryFamily = 'standard' | 'startup' | 'eternal' | 'reboot'

export interface HistoryPool {
  readonly id: string
  readonly family: HistoryFamily
  readonly name: string
  readonly date: string
  readonly sets: readonly string[]
  readonly count: number
  // The latest ordinary pairing. A deck saves both IDs independently.
  readonly list: string
  readonly lists: readonly string[]
}

type Costs = Readonly<Partial<Record<string, number>>>
export interface HistoryList {
  readonly id: string
  readonly family: HistoryFamily
  readonly name: string
  readonly date: string
  readonly kind: 'ban' | 'balance' | 'points' | 'mwl' | 'sunset' | 'other'
  readonly version: string
  readonly banned: readonly string[]
  readonly restricted: readonly string[]
  readonly bannedSubtypes: readonly string[]
  readonly points: Costs
  readonly penalty: Costs
  readonly universal: Costs
  readonly copyLimits: Costs
  readonly pointLimit?: number
  readonly maxBigAgendas?: number
}

export const historyPools = [...history.pools, ...reboot.pools] as readonly HistoryPool[]
export const historyLists = history.lists as readonly HistoryList[]

const pools = new Map(historyPools.map(pool => [pool.id, pool]))
const lists = new Map(historyLists.map(list => [list.id, list]))
export const historyPool = (id: string) => pools.get(id)
export const historyList = (id: string) => lists.get(id)

// A design qualifies via any printing in the archived pool. Never consult
// the current set index: new printings must not change old deck legality.
const designs = new Map<string, Set<string>>()
export function inHistoryPool(id: string, card: string) {
  let members = designs.get(id)
  if (!members) {
    const pool = historyPool(id)
    if (!pool) return false
    // Reboot replaces individual designs even in the original Core Set.
    const sets: Record<string, string[]> = pool.family === 'reboot' ? reboot.sets : history.sets
    members = new Set(pool.sets.flatMap(set => sets[set]))
    designs.set(id, members)
  }
  return members.has(card)
}

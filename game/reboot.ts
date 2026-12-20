import pools from './data/rebootPools.json' with { type: 'json' }

// Use only to share a rule or strategy. Card identity, deck legality,
// targeting a named design and persisted IDs always use the exact ID.
const originals: ReadonlyMap<string, string> = new Map(Object.entries(pools.base))
export const baseDesign = (id: string) => originals.get(id) ?? id

// Progress for a reused ability belongs to its original declaration, while
// the source and every selected physical copy retain the exact design.
export const declaresRule = (id: string, rule: string) => id === rule || originals.get(id) === rule

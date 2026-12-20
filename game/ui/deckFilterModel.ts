// These filters organize decks, without deciding whether a seat can play them.
import { cards, formatSpec, type Deck } from '../catalog.ts'
import { deckLabelKey, type Organization } from '../deckOrganization.ts'
import type { DeckGroup } from './deckPicker.tsx'

export type Entry = { id: string; deck: Deck; group: DeckGroup }
export const scopes = { all: 'All decks', saved: 'My decks', favorites: 'Favorites', recent: 'Recent' } as const
export const sorts = { default: 'Default', name: 'Name A–Z', identity: 'Identity', recent: 'Recent' } as const
export type Filters = {
  scope: keyof typeof scopes | 'archived'
  source: DeckGroup | ''
  faction: string
  family: string
  side: string
  sort: keyof typeof sorts
  labels: string[]
}
export const defaultFilters: Filters = {
  scope: 'all', source: '', faction: '', family: '', side: '', sort: 'default', labels: [],
}
export const familyOf = ({ deck }: Entry) => formatSpec(deck.format)?.pool.family ?? deck.format
export function factionOf({ deck }: Entry) {
  const faction = cards[deck.identity]?.faction ?? ''
  return faction.startsWith('neutral') ? 'neutral' : faction
}

export function labelNames(names: string[]) {
  const distinct = new Map<string, string>()
  for (const name of names) {
    const key = deckLabelKey(name)
    if (!distinct.has(key)) distinct.set(key, name)
  }
  return [...distinct.values()]
}

export function filterDecks<T extends Entry>(
  entries: T[], org: Organization, filters: Filters, selected: string | undefined,
  compare: (a: T, b: T) => number,
) {
  const { scope, source, faction, family, side, labels } = filters
  const sort = scope === 'recent' && filters.sort === 'default' ? 'recent' : filters.sort
  const keys = labels.map(deckLabelKey)
  const available = entries.filter(({ id }) =>
    scope === 'archived' ? org[id]?.archived : !org[id]?.archived || id === selected)
  const personal = available.filter(({ id, group }) =>
    scope === 'saved' ? group === 'saved' : scope === 'favorites' ? org[id]?.favorite
      : scope === 'recent' ? org[id]?.recent : true)
  const items = personal.filter(entry => {
    if (source && source !== entry.group || side && entry.deck.side !== side ||
        faction && factionOf(entry) !== faction || family && familyOf(entry) !== family) return false
    if (!keys.length) return true
    const assigned = org[entry.id]?.labels?.map(deckLabelKey)
    return assigned && keys.every(key => assigned.includes(key))
  })
  if (sort === 'recent') items.sort((a, b) => (org[b.id]?.recent ?? 0) - (org[a.id]?.recent ?? 0))
  else if (sort !== 'default') items.sort(compare)
  return { available, items, emptyScope: !personal.length, ordered: sort !== 'default' }
}

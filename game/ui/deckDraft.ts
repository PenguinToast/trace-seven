import { useMemo } from 'react'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { Library } from './deckPicker.tsx'
import { sameJson, uid, useStored } from './storage.ts'

// Keep the persisted draft and the version it was based on across reloads.
type Draft = { key: string; d: Deck; base?: Deck }

export function useDeckDraft(all: Library, save: (key: string, deck: Deck) => void) {
  const [draft, setDraft] = useStored<Draft>('draft', {
    key: 'spar-anarch',
    d: all['spar-anarch'],
    base: all['spar-anarch'],
  })
  const { key, base } = draft
  const latest = all[key]
  const { deck, conflict } = useMemo(() => {
    // An untouched draft follows profile updates. A divergent edit must save as a copy.
    const deck = base && latest && sameJson(base, draft.d) ? latest : draft.d
    const conflict = !!base && !sameJson(deck, latest) && !sameJson(base, latest)
    return { deck, conflict }
  }, [draft.d, latest, base])

  function edit(patch: Partial<Deck>) {
    setDraft({ key, base: conflict ? base : latest, d: { ...deck, ...patch, plan: undefined } })
  }

  function setCount(id: string, count: number) {
    const cards = { ...deck.cards, [id]: count }
    if (count < 1) delete cards[id]
    edit({ cards })
  }

  function load(id: string) {
    setDraft({ key: id, d: all[id], base: all[id] })
  }

  function loadImport(imported: Deck) {
    setDraft({ key: 'imported', d: imported })
  }

  function commit(duplicate: boolean) {
    const copy = duplicate || conflict
    const id = copy || library[key] || key === 'imported' ? uid() : key
    const value = copy || library[key]?.name === deck.name ? { ...deck, name: deck.name + ' +' } : deck
    save(id, value)
    setDraft({ key: id, d: value, base: value })
    return id
  }

  return { key, deck, conflict, edit, setCount, load, loadImport, commit }
}

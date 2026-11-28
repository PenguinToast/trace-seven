import { useMemo } from 'react'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { Library } from './deckPicker.tsx'
import { sameJson, uid, useStored } from './storage.ts'

// Keep the persisted draft and the version it was based on across reloads.
type Draft = { key: string; d: Deck; base?: Deck }

export function copyName(deck: Deck, all: Library) {
  const names = new Set(Object.values(all).map(d => d.name))
  const stem = deck.name.trim().replace(/ \(copy(?: \d+)?\)$/, '') || 'Untitled deck'
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? ' (copy)' : ' (copy ' + n + ')'
    const prefix = stem.slice(0, 120 - suffix.length).replace(/\p{Cs}$/u, '')
    const name = prefix.trimEnd() + suffix
    if (!names.has(name)) return name
  }
}

export function useDeckDraft(all: Library, put: (key: string, deck?: Deck) => void) {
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
  const dirty = !sameJson(deck, latest)

  function edit(patch: Partial<Deck>) {
    const source = conflict ? base : latest
    const d = { ...deck, ...patch }
    // Restore the play guide if the player puts the original list back.
    d.plan = source?.identity === d.identity && sameJson(source.cards, d.cards) ? source.plan : undefined
    setDraft({ key, base: source, d })
  }

  function setCount(id: string, count: number) {
    const cards = { ...deck.cards, [id]: count }
    if (count < 1) delete cards[id]
    edit({ cards })
  }

  function load(id: string) {
    if (all[id]) setDraft({ key: id, d: all[id], base: all[id] })
  }

  function start(deck: Deck) {
    setDraft({ key: 'draft', d: deck })
  }

  function store(id: string, value: Deck, select: boolean) {
    put(id, value)
    if (select) setDraft({ key: id, d: value, base: value })
    return id
  }

  function duplicate(source: Deck, name: string, select: boolean) {
    return store(uid(), { ...source, name }, select)
  }

  function commit() {
    if (conflict || library[key] || !latest) {
      const name = conflict || library[key]?.name === deck.name ? copyName(deck, all) : deck.name
      return duplicate(deck, name, true)
    }
    return store(key, deck, true)
  }

  function rename(id: string, name: string) {
    if (library[id] || !all[id]) return
    const saved = { ...all[id], name }
    put(id, saved)
    // Rebase just the name. Card edits stay unsaved, and a conflicting
    // draft must never acquire permission to overwrite the newer list.
    if (key === id && !conflict) setDraft({ key, base: saved, d: { ...deck, name } })
  }

  function deleteDeck(id: string) {
    if (library[id] || !all[id]) return
    put(id)
    if (key !== id) return
    if (dirty) start(deck)
    else load(deck.side === 'corp' ? 'spar-hb' : 'spar-anarch')
  }

  return { key, deck, dirty, conflict, edit, setCount, load, start, commit, duplicate, rename, deleteDeck }
}

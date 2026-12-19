import { useCallback, useMemo } from 'react'
import type { Deck } from '../catalog.ts'
import { catalogKey, formatMessage, type Translate } from './i18n/messages.ts'
import { library } from '../lists.ts'
import type { Library } from './deckPicker.tsx'
import { sameJson, uid, useStored } from './storage.ts'

// Keep the persisted draft and the version it was based on across reloads.
type Draft = { key: string; d: Deck; base?: Deck }

// An untouched draft follows profile updates. A divergent edit must save as a copy.
function resolveDraft({ base, d }: Draft, latest?: Deck) {
  const deck = base && latest && sameJson(base, d) ? latest : d
  const dirty = !sameJson(deck, latest)
  const conflict = !!base && dirty && !sameJson(base, latest)
  return { deck, dirty, conflict }
}

export function copyName(deck: Deck, all: Library, t: Translate = formatMessage, id?: string) {
  const names = new Set(Object.values(all).map(d => d.name))
  const copy = t('copy')
  const source = id && library[id]?.name === deck.name ? t(catalogKey(deck.name)) : deck.name
  const stem = source.trim().replace(/ \(([^()]+?)(?: \d+)?\)$/, (suffix, label) =>
    label === copy || label === 'copy' ? '' : suffix) || t('Untitled deck')
  for (let n = 1; ; n++) {
    const suffix = ' (' + copy + (n === 1 ? '' : ' ' + n) + ')'
    const prefix = stem.slice(0, 120 - suffix.length).replace(/\p{Cs}$/u, '')
    const name = prefix.trimEnd() + suffix
    if (!names.has(name)) return name
  }
}

export function useDeckDraft(all: Library, put: (key: string, deck?: Deck) => void, t: Translate) {
  const [draft, setDraft] = useStored<Draft>('draft', {
    key: 'spar-anarch',
    d: all['spar-anarch'],
    base: all['spar-anarch'],
  })
  const { key } = draft
  const latest = all[key]
  const { deck, dirty, conflict } = useMemo(() => resolveDraft(draft, latest), [draft, latest])

  // Rows can keep the same handlers between edits. Read the current list at
  // dispatch so a second quick edit includes the first, even on another row.
  const edit = useCallback((patch: Partial<Deck> | ((deck: Deck) => Partial<Deck>)) => {
    setDraft(current => {
      const { deck, conflict } = resolveDraft(current, latest)
      const source = conflict ? current.base : latest
      const d = { ...deck, ...(typeof patch === 'function' ? patch(deck) : patch) }
      // Restore the play guide if the player puts the original list back.
      d.plan = source?.identity === d.identity && sameJson(source.cards, d.cards) ? source.plan : undefined
      return { key: current.key, base: source, d }
    })
  }, [latest, setDraft])

  const setCount = useCallback((id: string, count: number) => edit(deck => {
    const cards = { ...deck.cards, [id]: count }
    if (count < 1) delete cards[id]
    return { cards }
  }), [edit])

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
      const name = conflict || library[key]?.name === deck.name ? copyName(deck, all, t, key) : deck.name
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

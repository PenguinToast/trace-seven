import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { cardLegality, cards, fixedList, type Card, type Deck } from '../catalog.ts'
import { supported } from '../registry.ts'
import { LegalityBadge } from './formatRules.tsx'
import { Glyph } from './icons.tsx'

const pool = Object.values(cards)
const types = [...new Set(pool.map((card) => card.type))]

export function playableCards(deck: Deck) {
  const fixed = fixedList(deck.format)
  return new Set(
    pool.filter((card) => {
      if (card.side !== deck.side || !supported.has(card.id)) return false
      if (fixed) return card.id === deck.identity || card.id in deck.cards
      return cardLegality(card, deck.format) === 'legal'
    }),
  )
}

function searchCards(deck: Deck, playable: Set<Card>, showAll: boolean, type: string, search: string) {
  const query = search.toLowerCase().trim()
  // Searching by name explains a ban even when browsing only legal cards.
  const namedBans =
    !showAll && query && !fixedList(deck.format)
      ? pool.filter(
          (card) =>
            card.side === deck.side &&
            card.title.toLowerCase().includes(query) &&
            cardLegality(card, deck.format) === 'banned',
        )
      : []
  const candidates = showAll ? pool : [...playable, ...namedBans]
  return candidates.filter((card) => {
    if (type && type !== card.type) return false
    if (!query) return true
    const fields = [card.title, card.faction, card.set, card.text, ...card.subtypes]
    return fields.join(' ').toLowerCase().includes(query)
  })
}

type CatalogProps = {
  deck: Deck
  playable: Set<Card>
  type: string
  filter: (type: string) => void
  focus: () => void
  inspect: (id: string) => void
  setCount: (id: string, count: number) => void
}

export function DeckCatalog({ deck, playable, type, filter, focus, inspect, setCount }: CatalogProps) {
  const [search, find] = useState('')
  const [showAll, setShowAll] = useState(false)
  const isFixed = fixedList(deck.format)
  const selected = useMemo(
    () => searchCards(deck, playable, showAll, type, search),
    [deck, playable, showAll, type, search],
  )
  const gallery = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (gallery.current) gallery.current.scrollTop = 0
  }, [search, showAll, type, deck.format, deck.side])

  return (
    <article className="panel collection" aria-label="Catalog" onFocusCapture={focus}>
      <div className="collectionFilters">
        <div className="row">
          <input
            placeholder="Find cards"
            aria-label="Search name, faction, subtype or text"
            type="search"
            value={search}
            onChange={(e) => find(e.target.value)}
          />
          <select aria-label="Type" value={type} onChange={(e) => filter(e.target.value)}>
            <option value="">All types</option>
            {types.map((t) => (
              <option key={t}>{t}</option>
            ))}
          </select>
        </div>
        <label>
          <input type="checkbox" checked={showAll} onChange={(e) => setShowAll(e.target.checked)} />
          Show all sets and banned cards
        </label>
      </div>
      <div ref={gallery} className="gallery">
        {!selected.length && <p>No matching cards.</p>}
        {selected.map((c) => (
          <div key={c.id}>
            <button className="bare" data-preview={c.art} onClick={() => inspect(c.id)}>
              <img loading="lazy" src={c.art} alt={c.title} />
              <span aria-hidden="true">{c.title}</span>
            </button>
            <LegalityBadge card={c} format={deck.format} />
            {!supported.has(c.id) ? (
              <small>Catalog only</small>
            ) : (
              !isFixed &&
              playable.has(c) &&
              c.type !== 'identity' && (
                <button
                  aria-label={'Add ' + c.title}
                  onClick={() => setCount(c.id, (deck.cards[c.id] || 0) + 1)}
                >
                  <Glyph name="plus" /> Add {deck.cards[c.id] ? ' · ' + deck.cards[c.id] : ''}
                </button>
              )
            )}
          </div>
        ))}
      </div>
    </article>
  )
}

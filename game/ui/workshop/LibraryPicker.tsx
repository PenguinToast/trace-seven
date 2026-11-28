import { useEffect, useMemo, useRef, useState } from 'react'
import { cards, fixedList, formats, validate } from '../../catalog.ts'
import { library } from '../../lists.ts'
import type { Side } from '../../types.ts'
import { factions, sparringLabels, sparringSet, type Library } from '../deckPicker.tsx'
import { FormatLabel } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { identityName, Modal } from '../shared.tsx'
import { DeckActions, type ManageDeck } from './DeckActions.tsx'
import { normalize } from './search.ts'
import './library.css'

const groups = {
  saved: 'Saved decks', ...sparringLabels, teaching: 'Teaching decks', other: 'Other decks',
}

function indexDecks(all: Library) {
  return Object.entries(all).map(([id, deck]) => {
    const set = sparringSet(id)
    const group = !library[id] ? groups.saved : set ? groups[set]
      : fixedList(deck.format) ? groups.teaching : groups.other
    const identity = cards[deck.identity]
    const needsEdits = !library[id] && validate(deck).length > 0
    const subtitle = identity
      ? [factions[identity.faction], identityName(identity.title)].filter(Boolean).join(' · ')
      : 'Choose an identity'
    const name = deck.name.trim() || 'Untitled deck'
    const words = normalize([name, deck.side, group, identity?.title, identity?.faction,
      identity?.faction === 'haas_bioroid' ? 'hb' : '', formats[deck.format]].join(' '))
    return { id, deck, name, group, identity, needsEdits, subtitle, words }
  })
}

export function LibraryPicker({ all, selected, load, manage, feedback, close }: {
  all: Library
  selected: string
  load: (id: string) => void
  manage: ManageDeck
  feedback?: { message: string; id?: string }
  close: () => void
}) {
  const [query, setQuery] = useState('')
  const [side, setSide] = useState<Side | ''>('')
  const input = useRef<HTMLInputElement>(null)
  const results = useRef<HTMLDivElement>(null)
  const decks = useMemo(() => indexDecks(all), [all])
  const terms = normalize(query).split(' ')
  const hits = decks.filter(({ deck, words }) =>
    (!side || deck.side === side) && terms.every(term => words.includes(term)))
  useEffect(() => {
    if (matchMedia('(pointer: fine)').matches) input.current?.focus()
  }, [])
  useEffect(() => { results.current?.scrollTo(0, 0) }, [query, side])

  return <Modal label="Deck library" close={close}>
    <div className="ws-library">
      <h2>Deck library <span role="status">{hits.length} {hits.length === 1 ? 'deck' : 'decks'}</span></h2>
      <div className="ws-library-filters">
        <div className="ws-search">
          <Glyph name="search" />
          <input ref={input} type="search" aria-label="Search decks" placeholder="Name, faction, format…"
            value={query} onChange={e => setQuery(e.target.value)}
            onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); setQuery('') }
              if (e.key !== 'Enter') return
              e.preventDefault()
              if (hits.length === 1) load(hits[0].id)
              else results.current?.querySelector('button')?.focus()
            }} />
          {query && <button className="bare" aria-label="Clear deck search" onClick={() => {
            setQuery('')
            input.current?.focus()
          }}><Glyph name="close" /></button>}
        </div>
        <div className="segments" role="group" aria-label="Deck side">
          {(['', 'corp', 'runner'] as const).map(s =>
            <button key={s} className={s} aria-pressed={s === side} onClick={() => setSide(s)}>
              {s ? sideName(s) : 'Both'}
            </button>)}
        </div>
      </div>
      <div className="ws-library-results" ref={results}>
        {!hits.length && <div className="ws-empty">
          <p>No matching decks.</p>
          <button onClick={() => { setSide(''); setQuery('') }}>Show all decks</button>
        </div>}
        {Object.values(groups).map(label => {
          const entries = hits.filter(hit => hit.group === label)
          return !!entries.length && <section key={label}>
            <h3>{label}</h3>
            {entries.map(({ id, deck, name, identity, subtitle, needsEdits }) =>
              <div key={id} className={'ws-library-row ' + deck.side}>
                <button className="ws-load" onClick={() => load(id)} aria-current={selected === id || undefined}
                  aria-label={[name, sideName(deck.side), subtitle, formats[deck.format], needsEdits && 'Needs edits'].filter(Boolean).join(' · ')}>
                  {identity && <img src={identity.art} data-preview={identity.art} alt="" loading="lazy" />}
                  <span>
                    <strong>{name} {selected === id && <Glyph name="check" />}</strong>
                    {subtitle}
                    {needsEdits && <b>Needs edits</b>}
                  </span>
                </button>
                <div className="ws-library-meta">
                  <b><Glyph name={deck.side} /> {sideName(deck.side)}</b>
                  <FormatLabel format={deck.format} />
                </div>
                <DeckActions id={id} name={name} manage={manage} />
              </div>)}
          </section>
        })}
      </div>
      {feedback && <div className="ws-library-status" role="status">
        <Glyph name="check" /><span>{feedback.message}</span>
        {feedback.id && all[feedback.id] && feedback.id !== selected &&
          <button className="bare" onClick={() => load(feedback.id!)}>Open <Glyph name="arrow" /></button>}
      </div>}
    </div>
  </Modal>
}

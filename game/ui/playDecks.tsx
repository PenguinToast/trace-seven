import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cards, fixedList, formats, validate, type Deck } from '../catalog.ts'
import worlds from '../data/worlds.json' with { type: 'json' }
import { library, sparring } from '../lists.ts'
import type { Side } from '../types.ts'
import { IdentityArt, IdentityRules } from './cards/IdentityRules.tsx'
import { cardMentions } from './cards/cardMentions.tsx'
import { faction, InspectDeck, sparringLabels, sparringSet, type Library } from './deckPicker.tsx'
import { deckSummary } from './deckSummary.ts'
import { FormatLabel } from './formatRules.tsx'
import { Glyph } from './icons.tsx'
import { sideName } from './playerName.ts'
import { Details, identityName, Modal } from './shared.tsx'
import { normalize, searchCards } from './workshop/search.ts'
import './playDecks.css'

const groups = { saved: 'Saved', ...sparringLabels, worlds: 'Worlds',
  teaching: 'Teaching', other: 'Other' }
type Group = keyof typeof groups

function deckGroup(id: string): Group {
  if (!library[id]) return 'saved'
  if (Object.hasOwn(worlds, id)) return 'worlds'
  if (fixedList(library[id].format)) return 'teaching'
  return sparringSet(id) ?? 'other'
}

export function DeckPreview({ id, deck, opponent, action, browsing, query = '' }: {
  id: string; deck: Deck; opponent?: boolean; action?: ReactNode; browsing?: boolean; query?: string
}) {
  const [detail, inspect] = useState('')
  const card = cards[deck.identity]
  const mention = useMemo(() => cardMentions(Object.keys(deck.cards), inspect), [deck.cards])
  const summary = useMemo(() => deckSummary(deck), [deck])
  return <div className="deckPreview" data-faction={card.faction}>
    <div className="deckTitle">
      <IdentityArt card={card} inspect={() => inspect(card.id)} />
      <div>
        <h3>{deck.name}</h3>
        <span className="ws-faction">{faction(deck)}</span> · {identityName(card.title)}
      </div>
      {action}
    </div>
    <div className="deckAbility">
      <small>Identity ability</small>
      {fixedList(deck.format) ? 'This teaching identity has no special ability.' :
        <IdentityRules card={card} query={query} />}
    </div>
    <div className="deckPlan">
      <small>{deck.plan?.trim() ? 'Game plan' : 'In this deck'}</small>
      {mention(summary)}
      {opponent && sparring[id] && <details>
        <summary>How to face this deck</summary>
        {mention(sparring[id].counter)}
      </details>}
    </div>
    <div className="deckExtras">
      {browsing ? <span>{groups[deckGroup(id)]} · {formats[deck.format]}</span> : <FormatLabel format={deck.format} />}
      <InspectDeck id={id} deck={deck} />
    </div>
    {detail && <Modal close={() => inspect('')} label={cards[detail].title} wide>
      <Details card={cards[detail]} />
    </Modal>}
  </div>
}

type Choices = {
  side: Side
  lists: Library
  selected?: string
  choose: (id: string) => void
  opponent?: boolean
  format?: string
  workshop?: () => void
  disabled?: boolean
}

function indexDecks(lists: Library, selected?: string) {
  const order = Object.keys(groups)
  return Object.entries(lists).filter(([id, d]) => library[id] || !validate(d).length)
    .map(([id, deck]) => ({
      id, deck, group: deckGroup(id),
      words: normalize([deck.name, groups[deckGroup(id)], formats[deck.format], deck.plan,
        ...Object.keys(deck.cards).map(k => cards[k].title)].join(' ')),
    }))
    .sort((a, b) => Number(b.id === selected) - Number(a.id === selected) ||
      order.indexOf(a.group) - order.indexOf(b.group))
}

export function DeckBrowser({ side, lists, selected, choose, opponent, disabled, format, workshop, close }: Choices & {
  close: () => void
}) {
  const [query, search] = useState('')
  const [group, filter] = useState<Group | ''>('')
  const results = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const index = useMemo(() => indexDecks(lists, selected), [lists, selected])
  const types = (Object.keys(groups) as Group[]).filter(k => index.some(d => d.group === k))
  const terms = normalize(query).split(' ').filter(Boolean)
  const hits = index.filter(d => (!group || d.group === group) && terms.every(term =>
    d.words.includes(term) || searchCards(term, [cards[d.deck.identity]]).length))
  const title = opponent ? 'Choose AI deck' : 'Choose deck'
  const drafts = Object.keys(lists).length - index.length
  function use(id: string) {
    if (disabled) return
    if (selected !== id) choose(id)
    close()
  }
  useLayoutEffect(() => { results.current!.scrollTop = 0 }, [group, query])
  return createPortal(<Modal label={title} close={close}>
    <div className={'deckBrowse ' + side}>
      <div className="deckBrowseHead">
        <h2>{title}</h2>
        <span>{sideName(side)}{format && ' · ' + formats[format] + ' legal'}</span>
        {workshop && <button className="bare" onClick={workshop}>Deck workshop <Glyph name="arrow" /></button>}
      </div>
      <div className="ws-search">
        <Glyph name="search" />
        <input type="search" aria-label="Search decks" placeholder="Name, faction, ability or card"
          ref={input} value={query} onChange={e => search(e.target.value)} onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape' && query) { e.preventDefault(); search('') }
            if (e.key === 'Enter') {
              e.preventDefault()
              if (hits.length === 1) use(hits[0].id)
              else results.current?.querySelector<HTMLButtonElement>('.useDeck')?.focus()
            }
          }} />
        {query && <button aria-label="Clear deck search" onClick={() => { search(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button>}
      </div>
      <div className="deckBrowseGroups" role="group" aria-label="Deck collection">
        {types.length > 1 && <>
          <button aria-pressed={!group} onClick={() => filter('')}>All</button>
          {types.map(k => <button key={k} aria-pressed={group === k}
            onClick={() => filter(group === k ? '' : k)}>{groups[k]}</button>)}
        </>}
        <span role="status">{hits.length} {hits.length === 1 ? 'deck' : 'decks'}</span>
      </div>
      <div className="deckResults" ref={results}>
        {!!drafts && <p>{drafts} saved {drafts === 1 ? 'deck needs' : 'decks need'} edits in the workshop.</p>}
        {!hits.length && <div className="ws-empty">
          <h3>{index.length ? 'No matching decks' : 'No playable decks'}</h3>
          {!!index.length && <button onClick={() => { filter(''); search('') }}>Show all decks</button>}
        </div>}
        <div className="deckChoices">
          {hits.map(({ id, deck }) => <article key={id} data-current={id === selected || undefined}>
            <DeckPreview deck={deck} id={id} opponent={opponent} browsing query={query}
              action={<button className="useDeck" disabled={disabled} aria-current={id === selected || undefined}
                aria-label={'Use ' + deck.name} onClick={() => use(id)}>
                {id === selected ? <><Glyph name="check" />Current</> : 'Use'}
              </button>} />
          </article>)}
        </div>
      </div>
    </div>
  </Modal>, document.body)
}

export function ChangeDeck({ all, ...props }: Choices & { all?: boolean }) {
  const [show, open] = useState(false)
  return <>
    {all ? <button aria-haspopup="dialog" onClick={() => open(true)}>
      <Glyph name="search" /> All decks</button>
    : <button aria-haspopup="dialog" disabled={props.disabled} className="changeDeck"
      aria-label={props.opponent ? 'Change AI deck' : 'Change deck'} onClick={() => open(true)}>
      <Glyph name="swap" /> Change deck
    </button>}
    {show && <DeckBrowser {...props} close={() => open(false)} />}
  </>
}

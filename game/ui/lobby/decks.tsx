import { useMemo, useState } from 'react'
import { cards, decks, fixedList, formats, validate, type Deck } from '../../catalog.ts'
import { library, sparring } from '../../lists.ts'
import type { Side } from '../../types.ts'
import { faction, InspectDeck, sparringSet, sparringLabels, type Library } from '../deckPicker.tsx'
import { FormatLabel } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { identityName, Modal } from '../shared.tsx'
import { sameJson } from '../storage.ts'
import { sideName } from '../playerName.ts'

function choices(all: Library, side: Side, format: string) {
  const lists: Library = {}
  for (const [key, deck] of Object.entries(all)) {
    if (deck.side !== side || fixedList(deck.format) !== fixedList(format)) continue
    const candidate = { ...deck, format }
    if (!validate(candidate).length) lists[key] = candidate
  }
  return lists
}

function DeckFace({ deck }: { deck: Deck }) {
  const id = cards[deck.identity]
  return <>
    <img src={id.art} alt="" data-preview={id.art} loading="lazy" />
    <span>
      {fixedList(deck.format) ? <strong>{identityName(id.title)}</strong> : <>
        <strong>{deck.name}</strong>
        <span>{[faction(deck), identityName(id.title)].filter(Boolean).join(' · ')}</span>
      </>}
    </span>
  </>
}

export function RoomDeck({ all, deck, side, format, disabled, choose, workshop }: {
  all: Library
  deck?: Deck
  side: Side
  format: string
  disabled: boolean
  choose: (deck: Deck) => void
  workshop: () => void
}) {
  const [show, open] = useState(false)
  const lists = useMemo(() => choices(all, side, format), [all, side, format])
  const key = deck && Object.keys(lists).find(k => lists[k].identity === deck.identity &&
    lists[k].name === deck.name && sameJson(lists[k].cards, deck.cards))
  const picked = key ? lists[key] : deck
  const groups = [
    ['Saved decks', Object.keys(lists).filter(k => !library[k])],
    ...Object.entries(sparringLabels).map(([set, label]) =>
      [label, Object.keys(lists).filter(k => sparringSet(k) === set)] as const),
    ['Game decks', Object.keys(lists).filter(k => library[k] && !sparring[k])],
  ] as const

  return <>
    {picked ? (
      <div className={'mpDeck ' + side}>
        <small>{fixedList(format) ? 'Your preset deck' : 'Your deck'}</small>
        <DeckFace deck={picked} />
        <div>
          <InspectDeck id={key || ''} deck={picked} />
          {!fixedList(format) && <button className="bare" disabled={disabled}
            onClick={() => open(true)}>Change deck</button>}
        </div>
      </div>
    ) : (
      <button className={'primary mpChoose ' + side} disabled={disabled}
        onClick={() => fixedList(format) ? choose(decks[format + '-' + side]) : open(true)}>
        <Icon name="deck" />{fixedList(format) ? 'Use preset deck' : 'Choose deck'}
      </button>
    )}
    {show && <Modal close={() => open(false)} label="Choose deck">
      <div className={'mpPicker ' + side}>
        <small>{sideName(side)} · <FormatLabel format={format} /></small>
        <h2>Choose deck</h2>
        {groups.map(([label, ids]) => !!ids.length && <section key={label}>
          <h3>{label}</h3>
          {ids.map(id => (
            <article key={id}>
              <button className="mpOption" aria-pressed={key === id} disabled={disabled} onClick={() => {
                if (key !== id) choose(lists[id])
                open(false)
              }}>
                <DeckFace deck={lists[id]} />
                <Glyph name={key === id ? 'check' : 'chevron'} />
              </button>
              <InspectDeck compact id={id} deck={lists[id]} />
            </article>
          ))}
        </section>)}
        <p>Only decks legal in {formats[format]} are shown.</p>
        <button onClick={workshop}>Deck workshop <Glyph name="arrow" /></button>
      </div>
    </Modal>}
  </>
}

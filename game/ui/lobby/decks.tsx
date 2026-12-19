import { type NativeDisabled } from '../disabled.ts'
import { useMemo, useState } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { decks, fixedList, type Deck } from '../../catalog.ts'
import type { Message } from '../../engine/messages.ts'
import type { Side } from '../../types.ts'
import type { Library } from '../deckPicker.tsx'
import { DeckBrowser, DeckPreview } from '../playDecks.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { sameJson } from '../storage.ts'
import { sideName } from '../playerName.ts'

function choices(all: Library, side: Side, format: string) {
  const lists: Library = {}
  for (const [key, deck] of Object.entries(all)) {
    if (deck.side !== side || fixedList(deck.format) !== fixedList(format)) continue
    // Submit a room-specific copy. Never retag or filter a saved deck away.
    lists[key] = { ...deck, format }
  }
  return lists
}

export function RoomDeck({ all, deck, issues, side, format, disabled, choose, workshop }: {
  all: Library
  deck?: Deck
  issues: Message[]
  side: Side
  format: string
  disabled: NativeDisabled
  choose: (deck: Deck) => void
  workshop: () => void
}) {
  const { t } = useLanguage()
  const [show, open] = useState(false)
  const lists = useMemo(() => choices(all, side, format), [all, side, format])
  const key = deck && Object.keys(lists).find(k => lists[k].identity === deck.identity &&
    lists[k].name === deck.name && sameJson(lists[k].cards, deck.cards))
  const picked = key ? lists[key] : deck && { ...deck, format }
  return <>
    {picked ? (
      <section className={'deckSeat ' + side} aria-label={t('Your deck')}>
        <div className="seatHeading">
          <small>{t(fixedList(format) ? 'Your preset deck' : 'Your deck')} · {t(sideName(side))}</small>
          {!fixedList(format) && <button className="changeDeck" disabled={disabled}
            onClick={() => open(true)} aria-haspopup="dialog"><Glyph name="swap" /> {t('Change deck')}</button>}
        </div>
        <DeckPreview key={key ?? picked.identity} id={key ?? ''} deck={picked} issues={issues} inRoom />
        {fixedList(format) && !!issues.length && <button disabled={disabled}
          onClick={() => choose(decks[format + '-' + side])}>{t('Use preset deck')}</button>}
      </section>
    ) : (
      <button className={'primary mpChoose ' + side} disabled={disabled}
        onClick={() => fixedList(format) ? choose(decks[format + '-' + side]) : open(true)}>
        <Icon name="deck" />{t(fixedList(format) ? 'Use preset deck' : 'Choose deck')}
      </button>
    )}
    {show && <DeckBrowser side={side} format={format} lists={lists} selected={key} disabled={disabled}
      choose={id => choose(lists[id])} workshop={workshop} close={() => open(false)} />}
  </>
}

import { editionDecks } from '../../lists.ts'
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
import { useRecentDeck } from '../useDeckOrganization.ts'

export function RoomDeck({ all, deck, issues, side, format, disabled, choose, workshop }: {
  all: Library
  deck?: Deck
  issues: Message[]
  side: Side
  format: string
  disabled: NativeDisabled
  choose: (deck: Deck) => Promise<boolean>
  workshop: () => void
}) {
  const { t } = useLanguage()
  const rememberDeck = useRecentDeck()
  const [show, open] = useState(false)
  const lists = useMemo(() => editionDecks(all, side, format), [all, side, format])
  const key = deck && Object.keys(lists).find(k => lists[k].identity === deck.identity &&
    lists[k].name === deck.name && sameJson(lists[k].cards, deck.cards))
  const picked = key ? lists[key] : deck && { ...deck, format }
  async function submit(id: string, deck: Deck) {
    if (await choose(deck)) rememberDeck(id)
  }
  function usePreset() {
    const id = format + '-' + side
    return submit(id, decks[id])
  }
  return <>
    {picked ? (
      <section className={'deckSeat ' + side} aria-label={t('Your deck')}>
        <div className="seatHeading">
          <small>{t(fixedList(format) ? 'Your preset deck' : 'Your deck')} · {t(sideName(side))}</small>
          {!fixedList(format) && <button className="changeDeck" disabled={disabled}
            onClick={() => open(true)} aria-haspopup="dialog"><Glyph name="swap" /> {t('Change deck')}</button>}
        </div>
        <DeckPreview key={key ?? picked.identity} id={key ?? ''} deck={picked} issues={issues} sharedRules />
        {fixedList(format) && !!issues.length && <button disabled={disabled}
          onClick={usePreset}>{t('Use preset deck')}</button>}
      </section>
    ) : (
      <button className={'primary mpChoose ' + side} disabled={disabled}
        onClick={() => fixedList(format) ? usePreset() : open(true)}>
        <Icon name="deck" />{t(fixedList(format) ? 'Use preset deck' : 'Choose deck')}
      </button>
    )}
    {show && <DeckBrowser inRoom side={side} format={format} lists={lists} selected={key} disabled={disabled}
      choose={id => submit(id, lists[id])} workshop={workshop} close={() => open(false)} />}
  </>
}

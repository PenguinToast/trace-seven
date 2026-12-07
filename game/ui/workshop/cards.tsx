import { useLanguage } from '../i18n/language.tsx'
import { memo, useCallback, useLayoutEffect, useMemo, useRef } from 'react'
import { useCardArt } from '../cards/artwork.ts'
import { cardLegality, cards, copyLimit, decks, factionLocked, fixedList, formats, type Card, type Deck } from '../../catalog.ts'
import { supported } from '../../registry.ts'
import { factions } from '../deckPicker.tsx'
import { Glyph } from '../icons.tsx'

export const prettify = (s: string) => s === 'ai' || s === 'ap' ? s.toUpperCase()
  : s.replaceAll('_', ' ').replace(/\b\w/g, ch => ch.toUpperCase())
export const factionName = (id: string) => factions[id] ?? 'Neutral'
export function useTitleOrder() {
  const { locale, card } = useLanguage()
  return useMemo(() => {
    const byName = new Intl.Collator(locale)
    return (a: Card, b: Card) => byName.compare(card(a).title, card(b).title)
  }, [locale, card])
}

export function typeLabel(type: string, t: (key: string) => string) {
  const label = t(type)
  return label === type ? prettify(type) : label
}
const iceAndBreakerRoles = new Set(['barrier', 'code gate', 'sentry', 'fracter', 'decoder', 'killer', 'ai'])

type DeckRules = Pick<Deck, 'identity' | 'side' | 'format'>

export function restriction(deck: DeckRules, card: Card, t: (s: string) => string = s => s) {
  if (card.side !== deck.side) return t('{side} only').replace('{side}', t(prettify(card.side)))
  if (!supported.has(card.id)) return t('Catalog only')
  if (fixedList(deck.format)) {
    const list = decks[deck.format + '-' + deck.side]
    return list.identity === card.id || list.cards[card.id] ? '' : t('Outside {format}').replace('{format}', formats[deck.format])
  }
  const status = cardLegality(card, deck.format)
  if (status === 'banned') return t('Banned in {format}').replace('{format}', formats[deck.format])
  if (status === 'outside') return t('Outside {format}').replace('{format}', formats[deck.format])
  if (card.type !== 'identity' && factionLocked(cards[deck.identity], card))
    return t('{side} only').replace('{side}', factionName(card.faction))
  return ''
}

export type CardSelection = { card: Card; list: Card[] }

// Rows only need the current ordering when opened. Keep their handler stable
// as counts change, including when the last copy leaves an In deck search.
export function useInspectCards(list: Card[], open: (selection: CardSelection) => void) {
  const current = useRef(list)
  useLayoutEffect(() => { current.current = list }, [list])
  return useCallback((card: Card) => open({ card, list: current.current }), [open])
}

export type CardActions = {
  deck: DeckRules
  setCount: (id: string, n: number) => void
  choose: (id: string) => void
}

type CardRowProps = CardActions & { card: Card; count: number; compact?: boolean }

export function Quantity({ card, count: n, deck, setCount, choose }: CardRowProps) {
  const { card: localize, t } = useLanguage()
  const title = localize(card).title
  const blocked = restriction(deck, card, t)
  if (card.type === 'identity' && !n) {
    if (card.id === deck.identity) return <span className="ws-current">{t('Your identity')}</span>
    if (blocked || fixedList(deck.format)) return null
    return <button aria-label={t('Use') + ' ' + title} onClick={() => choose(card.id)}>{t('Use')}</button>
  }
  if (fixedList(deck.format)) return n ? <span>×{n}</span> : null
  if (!n && blocked) return null
  const max = copyLimit(cards[deck.identity], card)
  return <div className="ws-qty" data-active={!!n}>
    <button disabled={!n} aria-label={t('Remove') + ' ' + title} onClick={() => setCount(card.id, n - 1)}>
      <Glyph name="minus" />
    </button>
    <b aria-live="polite" title={t('{n} of {max} copies').replace('{n}', String(n)).replace('{max}', String(max))}>{n}</b>
    <button disabled={!!blocked || n >= max || card.type === 'identity'} aria-label={t('Add') + ' ' + title}
      title={blocked || t('Limit {n} per deck').replace('{n}', String(max))} onClick={() => setCount(card.id, n + 1)}>
      <Glyph name="plus" />
    </button>
  </div>
}

// Each row depends on the deck rules and its own count. Expanding the
// catalog or editing a different card leaves the existing rows alone.
export const CardRow = memo(function CardRow(props: CardRowProps & { inspect: (card: Card) => void }) {
  const cardArt = useCardArt()
  const { card, compact, count, deck, inspect } = props
  const { card: localize, t } = useLanguage()
  const title = localize(card).title
  const id = cards[deck.identity]
  const max = copyLimit(id, card)
  const warning = restriction(deck, card, t) || (count > max ? t('Limit {n}').replace('{n}', String(max)) : '')
  const influence = card.faction !== id.faction && card.type !== 'identity' ? card.influence ?? 0 : 0
  const perCopy = influence ? influence + ' influence per copy' : undefined
  const roles = card.subtypes.filter(s => iceAndBreakerRoles.has(s))
  const subtypes = roles.length ? roles : compact ? [] : card.subtypes.slice(0, 1)
  return <div className="ws-card" data-faction={card.faction}>
    <button className="bare ws-inspect" data-preview={cardArt(card.art)}
      aria-label={t('Inspect') + ' ' + title} aria-description={warning || perCopy} onClick={() => inspect(card)}>
      {!compact && <img loading="lazy" src={cardArt(card.art)} alt="" />}
      <span>
        <strong>{title}</strong>
        {!compact && <span className="ws-meta">
          <span className="ws-faction">{factionName(card.faction)}</span> · {typeLabel(card.type, t)}
        </span>}
        {warning ? <span className="ws-warning">{warning}</span> :
          <span className="ws-stats">
            {card.cost != null && <span title={t('Cost')}>{card.cost}<Glyph name="credits" /></span>}
            {card.points != null && <span title={t('Advancements / points')}>{card.advancement} / {card.points}<Glyph name="points" /></span>}
            {subtypes.length > 0 && <span className="ws-subtype">{subtypes.map(prettify).join(' / ')}</span>}
            {influence > 0 && <span className="ws-faction" title={perCopy}>
              {compact ? Array.from({ length: influence }, (_, i) => <i key={i} />) : influence + ' ' + t('influence')}
            </span>}
          </span>}
      </span>
    </button>
    <Quantity {...props} />
  </div>
})

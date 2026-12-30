import { display } from '../i18n/slots.ts'
import { visibleLimit } from '../disabled.ts'
import { catalogKey, formatMessage, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { memo, useCallback, useLayoutEffect, useMemo, useRef } from 'react'
import { useCardArt } from '../cards/artwork.ts'
import { catalogOnly, outOfFaction, cardRestrictions, cardLegality, cards, copyLimit, decks, freeProgramCopy, factionLocked, fixedList, formats, type Card, type Deck } from '../../catalog.ts'
import { supported } from '../../registry.ts'
import { printedFactions, prettify, typeLabel } from '../cards/labels.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { cardLabel, identityName } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'

export function useTitleOrder() {
  const { locale, title } = useLanguage()
  return useMemo(() => {
    const byName = new Intl.Collator(locale)
    // Ordering the catalog only needs names, never the translated rules.
    return (a: Card, b: Card) => byName.compare(title(a), title(b))
  }, [locale, title])
}

const iceAndBreakerRoles = new Set(['barrier', 'code gate', 'sentry', 'fracter', 'decoder', 'killer', 'ai'])

type DeckRules = Pick<Deck, 'identity' | 'side' | 'format'>

export function restriction(deck: DeckRules, card: Card, t: Translate = formatMessage) {
  if (card.side !== deck.side) return t('{side} only', { side: t(catalogKey(prettify(card.side))) })
  if (!supported.has(card.id) || catalogOnly(card)) return t('Catalog only')
  if (fixedList(deck.format)) {
    const list = decks[deck.format + '-' + deck.side]
    return list.identity === card.id || list.cards[card.id] ? '' : t('Outside {format}', { format: t(formats[deck.format]) })
  }
  const status = cardLegality(card, deck.format)
  if (status === 'banned') return t('Banned')
  if (status === 'outside') return t('Outside pool')
  if (card.type !== 'identity' && factionLocked(cards[deck.identity], card))
    return t('{side} only', { side: printedFactions(card, t) })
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
  const { title: name, t } = useLanguage()
  const title = cardLabel(name(card))
  const blocked = display(restriction(deck, card, t))
  if (card.type === 'identity' && !n) {
    if (card.id === deck.identity) return <span className="ws-current">{t('Your identity')}</span>
    if (blocked || fixedList(deck.format)) return null
    return <button aria-label={t('Use') + ' ' + title} onClick={() => choose(card.id)}>{t('Use')}</button>
  }
  if (fixedList(deck.format)) return n ? <span>×{n}</span> : null
  if (!n && blocked) return null
  const id = cards[deck.identity]
  const max = copyLimit(id, card, deck.format)
  const add = t('Add') + ' ' + title
  const limit = t('Limit {n} per deck', { n: max })
  const reason = blocked || (card.type === 'identity' ? t('Choose an identity')
    : n < max ? undefined : copyLimit(id, card) < card.copies ? display(identityName(name(id), id) + ' · ' + limit) : limit)
  return <div className="ws-qty" data-active={!!n}>
    <button disabled={visibleLimit(!n, 'count')} aria-label={t('Remove') + ' ' + title} onClick={() => setCount(card.id, n - 1)}>
      <Glyph name="minus" />
    </button>
    <b aria-live="polite" title={t('{n} of {max} copies', { n, max })}>{n}</b>
    {reason ? <DisabledButton label={add} reason={reason}><Glyph name="plus" /></DisabledButton>
      : <button aria-label={add} title={limit} onClick={() => setCount(card.id, n + 1)}>
        <Glyph name="plus" />
      </button>}
  </div>
}

// Expanding the catalog or editing quantities leaves unchanged rows alone.
export const CardRow = memo(function CardRow(props: CardRowProps & { influenceCost: number; inspect: (card: Card) => void }) {
  const cardArt = useCardArt()
  const { card, compact, count, deck, inspect } = props
  const { title: name, t, translate, text } = useLanguage()
  const title = cardLabel(name(card))
  const id = cards[deck.identity]
  const max = copyLimit(id, card, deck.format)
  const warning = restriction(deck, card, t) || (count > max ? t('Limit {n}', { n: max }) : '')
  const effects = !warning && cardRestrictions(card, deck.format).map(translate).join(' · ')
  const influence = outOfFaction(id, card) && card.type !== 'identity' ? props.influenceCost : 0
  const exemption = freeProgramCopy(id.id, card) ? ' · ' + t('First copy of each program costs no influence') : ''
  const perCopy = influence ? t('{0} influence per copy', { 0: influence }) + exemption : undefined
  const dots = influence > 0 && <span className="ws-faction ws-dots" title={perCopy}>
    {Array.from({ length: influence }, (_, i) => <i key={i} />)}
  </span>
  const traits = (compact ? card.subtypes.filter(s => iceAndBreakerRoles.has(s)) : card.subtypes)
    .map(s => typeLabel(s, t))
  const subtypes = traits.join(compact ? ' / ' : ' • ')
  const faction = printedFactions(card, t)
  const type = typeLabel(card.type, t)
  const price = card.points != null ? <span title={t('Advancements / points')}>{card.advancement} / {card.points}<Glyph name="points" /></span>
    : card.cost != null ? <span title={t('Cost')}>{card.cost}<Glyph name="credits" /></span> : null
  const memory = card.memory == null ? undefined : text(card.memory + '[mu]')
  const costs = <>{price}{memory && <span className="ws-memory" title={memory}>{card.memory}<Glyph name="memory" /></span>}</>
  const description = [card.points != null ? t('Advancements / points') + ' ' + card.advancement + ' / ' + card.points
    : card.cost != null && t('Cost') + ' ' + card.cost, memory, type, subtypes, faction, perCopy, warning, effects]
  return <div className="ws-card" data-faction={card.faction}>
    <button className="bare ws-inspect" data-preview={cardArt(card.art)}
      aria-label={t('Inspect') + ' ' + title} aria-description={description.filter(Boolean).join(' · ')}
      onClick={() => inspect(card)}>
      {compact ? <span>
        <strong>{title}</strong>
        {effects && <small className="legality">{effects}</small>}
        {warning && <span className="ws-warning">{warning}</span>}
        {(!warning || memory) && <span className="ws-stats">{costs}
          {!warning && subtypes && <span className="ws-subtype">{subtypes}</span>}{!warning && dots}
        </span>}
      </span> : <>
        <img loading="lazy" src={cardArt(card.art)} alt="" />
        <span className="ws-heading"><strong>{title}</strong><span className="ws-stats">{costs}</span></span>
        <span className="ws-foot">
          <span className="ws-meta">
            {subtypes && <span className="ws-subtype">{traits.map((s, i) =>
              <span key={card.subtypes[i]}>{i > 0 && ' • '}<span>{s}</span></span>)}</span>}
            {type} · <span className="ws-faction">{faction} {dots}</span>
          </span>
          {effects && <small className="legality">{effects}</small>}
          {warning && <span className="ws-warning">{warning}</span>}
        </span>
      </>}
    </button>
    <Quantity {...props} />
  </div>
})

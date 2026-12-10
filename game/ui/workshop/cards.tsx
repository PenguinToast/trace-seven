import { formatMessage, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { memo, useCallback, useLayoutEffect, useMemo, useRef } from 'react'
import { useCardArt } from '../cards/artwork.ts'
import { cardLegality, cards, copyLimit, decks, factionLocked, fixedList, formats, type Card, type Deck } from '../../catalog.ts'
import { supported } from '../../registry.ts'
import { factionName, prettify, typeLabel } from '../cards/labels.ts'
import { cardRole } from './cardRole.ts'
import { identityMatch } from './identityMatch.ts'
import { identityName } from '../cards/names.ts'
import { richText } from '../richText.tsx'
import { Glyph } from '../icons.tsx'

export function useTitleOrder() {
  const { locale, card } = useLanguage()
  return useMemo(() => {
    const byName = new Intl.Collator(locale)
    return (a: Card, b: Card) => byName.compare(card(a).title, card(b).title)
  }, [locale, card])
}

const iceAndBreakerRoles = new Set(['barrier', 'code gate', 'sentry', 'fracter', 'decoder', 'killer', 'ai'])

type DeckRules = Pick<Deck, 'identity' | 'side' | 'format'>

export function restriction(deck: DeckRules, card: Card, t: Translate = formatMessage) {
  if (card.side !== deck.side) return t('{side} only', { side: t(prettify(card.side)) })
  if (!supported.has(card.id)) return t('Catalog only')
  if (fixedList(deck.format)) {
    const list = decks[deck.format + '-' + deck.side]
    return list.identity === card.id || list.cards[card.id] ? '' : t('Outside {format}', { format: t(formats[deck.format]) })
  }
  const status = cardLegality(card, deck.format)
  if (status === 'banned') return t('Banned in {format}', { format: t(formats[deck.format]) })
  if (status === 'outside') return t('Outside {format}', { format: t(formats[deck.format]) })
  if (card.type !== 'identity' && factionLocked(cards[deck.identity], card))
    return t('{side} only', { side: t(factionName(card.faction)) })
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
    <b aria-live="polite" title={t('{n} of {max} copies', { n, max })}>{n}</b>
    <button disabled={!!blocked || n >= max || card.type === 'identity'} aria-label={t('Add') + ' ' + title}
      title={blocked || t('Limit {n} per deck', { n: max })} onClick={() => setCount(card.id, n + 1)}>
      <Glyph name="plus" />
    </button>
  </div>
}

export function identityUse(identity: Card, name: string, traits: string[], t: Translate) {
  return traits.length ? t('{0} uses {1}', {
    0: identityName(name, identity.title), 1: traits.map(trait => typeLabel(trait, t)).join(' / '),
  }) : undefined
}

// Each row depends on the deck rules and its own count. Expanding the
// catalog or editing a different card leaves the existing rows alone.
export const CardRow = memo(function CardRow(props: CardRowProps & { inspect: (card: Card) => void }) {
  const cardArt = useCardArt()
  const { card, compact, count, deck, inspect } = props
  const { card: localize, t, text } = useLanguage()
  const title = localize(card).title
  const id = cards[deck.identity]
  const max = copyLimit(id, card)
  const blocked = restriction(deck, card, t)
  const warning = blocked || (count > max ? t('Limit {n}', { n: max }) : '')
  const influence = card.faction !== id.faction && card.type !== 'identity' ? card.influence ?? 0 : 0
  const perCopy = influence ? t('{0} influence per copy', { 0: influence }) : undefined
  const dots = influence > 0 && <span className="ws-faction ws-dots" title={perCopy}>
    {Array.from({ length: influence }, (_, i) => <i key={i} />)}
  </span>
  const role = !compact && cardRole(card)
  const cue = role ? t(role).replace(/[.。]$/u, '') : ''
  const used = compact || blocked ? [] : identityMatch(id.id, card)
  const why = used.length ? identityUse(id, localize(id).title, used, t) : undefined
  const traits = compact ? card.subtypes.filter(s => iceAndBreakerRoles.has(s))
    : [...used.filter(s => s !== card.type), ...card.subtypes.filter(s => !used.includes(s))]
  const subtypes = traits.map(s => typeLabel(s, t)).join(compact ? ' / ' : ' • ')
  const trait = (s: string) => used.includes(s)
    ? <span className="ws-match" title={why}>{typeLabel(s, t)}</span> : typeLabel(s, t)
  const faction = t(factionName(card.faction))
  const strength = !compact && card.strength != null ? t('Strength {0}', { 0: card.strength }) : ''
  const price = card.points != null ? <span title={t('Advancements / points')}>{card.advancement} / {card.points}<Glyph name="points" /></span>
    : card.cost != null ? <span title={t('Cost')}>{card.cost}<Glyph name="credits" /></span> : null
  const description = [text(cue), card.points != null ? t('Advancements / points') + ' ' + card.advancement + ' / ' + card.points
    : card.cost != null && t('Cost') + ' ' + card.cost, strength, typeLabel(card.type, t), subtypes, why, faction, perCopy, warning]
  return <div className="ws-card" data-faction={card.faction}>
    <button className="bare ws-inspect" data-preview={cardArt(card.art)}
      aria-label={t('Inspect') + ' ' + title} aria-description={description.filter(Boolean).join(' · ')}
      onClick={() => inspect(card)}>
      {compact ? <span>
        <strong>{title}</strong>
        {warning ? <span className="ws-warning">{warning}</span> :
          <span className="ws-stats">{price}{subtypes && <span className="ws-subtype">{subtypes}</span>}{dots}</span>}
      </span> : <>
        <img loading="lazy" src={cardArt(card.art)} alt="" />
        <span className="ws-summary">
          <span className="ws-heading"><strong>{title}</strong><span className="ws-stats">{price}</span></span>
          {cue && <span className="ws-purpose">{richText(cue)}</span>}
        </span>
        <span className="ws-foot">
          <span className="ws-meta">
            {traits.length > 0 && <span className="ws-subtype">{traits.map((s, i) =>
              <span key={s}>{i > 0 && ' • '}{trait(s)}</span>)}</span>}
            {trait(card.type)}{strength && ' · ' + strength} · <span className="ws-faction">{faction} {dots}</span>
          </span>
          {warning && <span className="ws-warning">{warning}</span>}
        </span>
      </>}
    </button>
    <Quantity {...props} />
  </div>
})

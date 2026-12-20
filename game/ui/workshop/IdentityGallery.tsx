import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { memo, useLayoutEffect, useRef, useState } from 'react'
import { cardLegality, cards, decks, fixedList, type Card } from '../../catalog.ts'
import { sparringSets } from '../../lists.ts'
import { supported } from '../../registry.ts'
import type { Side } from '../../types.ts'
import { IdentityArt, IdentityRules } from '../cards/IdentityRules.tsx'
import { LegalityBadge } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { canonicalSpelling, cardLabel, identityName, originalIdentityName } from '../cards/names.ts'
import { Details, Modal } from '../shared.tsx'
import { factionName } from '../cards/labels.ts'
import { searchCards, searchTitles } from './search.ts'

const beginner = new Set(Object.values(sparringSets.faction).map(deck => deck.identity))
const identities = Object.values(cards).filter(c => c.type === 'identity' && supported.has(c.id))
  .sort((a, b) => Number(beginner.has(b.id)) - Number(beginner.has(a.id)) ||
    originalIdentityName(canonicalSpelling(a)).localeCompare(originalIdentityName(canonicalSpelling(b))))

export function legalIdentities(side: Side, format: string) {
  return fixedList(format)
    ? [cards[decks[format + '-' + side].identity]]
    : identities.filter(c => c.side === side && cardLegality(c, format) === 'legal')
}

type Choice = { card: Card; format: string; pick: (card: Card) => void }

const IdentityTile = memo(function IdentityTile({ card, format, pick, selected, legal, inspect, query }: Choice & {
  selected: boolean; legal: boolean; inspect: (card: Card) => void; query: string
}) {
  const { card: localize, t, phrase } = useLanguage()
  const title = cardLabel(localize(card).title)
  const fixed = fixedList(format)
  return <article className="identityTile" data-faction={card.faction}
    data-selected={selected || undefined} data-locked={!legal || (fixed && selected) || undefined}>
    <header>
      <IdentityArt card={card} inspect={() => inspect(card)} />
      <div>
        <button className="bare pickIdentity" aria-pressed={selected} aria-label={t('Select') + ' ' + title}
          disabled={visibleLimit(!legal || (fixed && selected), 'status')} onClick={() => pick(card)}>
          <strong>{identityName(title, card)}</strong>
          <Glyph name="check" />
        </button>
        <div className="identityStats">
          <span className="ws-faction">{t(factionName(card.faction))}</span>
          {!fixed && <span>{card.minSize}+ {t('cards')} · {card.limit === null ? t('Unlimited influence') : card.limit + ' ' + t('influence')}
            {card.link > 0 && ' · ' + card.link + ' ' + phrase('link', 'Link')}</span>}
        </div>
      </div>
    </header>
    <LegalityBadge card={card} format={format} />
    <IdentityRules card={card} query={query} />
  </article>
})

export const IdentityGallery = memo(function IdentityGallery({ card, format, pick, legal }: Choice & { legal: Card[] }) {
  const language = useLanguage()
  const { card: localize, t, quantity } = language
  const [query, search] = useState('')
  const [faction, filter] = useState('')
  const [detail, inspect] = useState<Card>()
  // Pin the initial choice. Selecting a different tile shouldn't move it.
  const [initial] = useState(card)
  const scroll = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const fixed = fixedList(format)
  const groups = [...new Set(legal.map(c => c.faction))].sort((a, b) =>
    Number(a.startsWith('neutral')) - Number(b.startsWith('neutral')) || a.localeCompare(b))
  const eligible = legal.includes(initial) ? [initial, ...legal.filter(c => c !== initial)] : legal
  const visible = (c: Card) => !faction || c.faction === faction
  const matches = searchCards(query, eligible.filter(visible), language)
  // Like the catalog, explain out-of-pool or banned identities when sought by name.
  const blocked = query ? searchTitles(query, identities.filter(c =>
    c.side === card.side && c.formats.length && !legal.includes(c) && visible(c)), language) : []

  useLayoutEffect(() => { scroll.current!.scrollTop = 0 }, [query, faction])
  return <div className="identityPanel">
    {!fixed && <div className="identityTools">
      <div className="ws-search">
        <Glyph name="search" />
        <input ref={input} type="search" value={query} aria-label={t('Search identities')}
          placeholder={t('Search identities or abilities')} onChange={e => search(e.target.value)}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape' && query) { e.preventDefault(); search('') }
            if (e.key === 'Enter' && matches.length) { e.preventDefault(); pick(matches[0]) }
          }} />
        {query && <button aria-label={t('Clear identity search')} onClick={() => { search(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button>}
      </div>
      <div className="identityFactions" role="group" aria-label={t('Identity faction')}>
        {['', ...groups].map(f => <button key={f} data-faction={f} aria-pressed={faction === f}
          onClick={() => filter(f === faction ? '' : f)}>{f ? t(factionName(f)) : t('All')}</button>)}
      </div>
    </div>}
    <div className="identityScroll" ref={scroll} role="group" aria-label={t('Identities')}>
      <div role="status" className="identityCount">
        {fixed ? t('Preset list. Change format to customize it.')
          : quantity(matches.length, 'identity')}
      </div>
      {!matches.length && !blocked.length && <div className="ws-empty">
        <h3>{t('No matching identities')}</h3>
        <button onClick={() => { search(''); filter('') }}>{t('Clear search and faction')}</button>
      </div>}
      <div className="identityGrid">
        {[...matches, ...blocked].map(c => <IdentityTile key={c.id} card={c} format={format}
          pick={pick} selected={card === c} legal={legal.includes(c)} inspect={inspect} query={query} />)}
      </div>
    </div>
    {detail && <Modal close={() => inspect(undefined)} label={cardLabel(localize(detail).title)} wide>
      <Details card={detail}>
        <LegalityBadge card={detail} format={format} />
        {detail !== card && legal.includes(detail) && <button className="primary"
          onClick={() => { pick(detail); inspect(undefined) }}>{t('Select identity')}</button>}
      </Details>
    </Modal>}
  </div>
})

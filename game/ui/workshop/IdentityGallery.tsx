import { useLayoutEffect, useRef, useState } from 'react'
import { cardLegality, cards, decks, fixedList, formats, type Card } from '../../catalog.ts'
import { sparringSets } from '../../lists.ts'
import { supported } from '../../registry.ts'
import type { Side } from '../../types.ts'
import { PrintedRules } from '../cards/PrintedRules.tsx'
import { LegalityBadge } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { Details, identityName, Modal } from '../shared.tsx'
import { factionName } from './cards.tsx'
import { searchCards, searchTitles } from './search.ts'

const beginner = new Set(Object.values(sparringSets.faction).map(deck => deck.identity))
const identities = Object.values(cards).filter(c => c.type === 'identity' && supported.has(c.id))
  .sort((a, b) => Number(beginner.has(b.id)) - Number(beginner.has(a.id)) ||
    identityName(a.title).localeCompare(identityName(b.title)))

export function legalIdentities(side: Side, format: string) {
  return fixedList(format)
    ? [cards[decks[format + '-' + side].identity]]
    : identities.filter(c => c.side === side && cardLegality(c, format) === 'legal')
}

type Choice = { card: Card; format: string; pick: (card: Card) => void }

function IdentityTile({ card, format, pick, selected, legal, inspect, query }: Choice & {
  selected: boolean; legal: boolean; inspect: (card: Card) => void; query: string
}) {
  const fixed = fixedList(format)
  return <article className="identityTile" data-faction={card.faction}
    data-selected={selected || undefined} data-locked={!legal || (fixed && selected) || undefined}>
    <header>
      <button className="identityArt" data-preview={card.art} aria-label={'Inspect ' + card.title}
        aria-haspopup="dialog" onClick={() => inspect(card)}>
        <img loading="lazy" src={card.art} alt="" />
        <Glyph name="info" />
      </button>
      <div>
        <button className="bare pickIdentity" aria-pressed={selected} aria-label={'Select ' + card.title}
          disabled={!legal || (fixed && selected)} onClick={() => pick(card)}>
          <strong>{identityName(card.title)}</strong>
          {selected && <Glyph name="check" />}
        </button>
        <div className="identityStats">
          <span className="ws-faction">{factionName(card.faction)}</span>
          {!fixed && <span>{card.minSize}+ cards · {card.limit === null ? 'Unlimited influence' : card.limit + ' influence'}
            {card.link > 0 && ' · ' + card.link + ' link'}</span>}
        </div>
      </div>
    </header>
    {!legal && <LegalityBadge card={card} format={format} />}
    <div className="rulesText printedRules"><PrintedRules id={card.id} rules={card.text} /></div>
    {card.faces.length > 0 && <details open={!!query && !searchCards(query, [{ ...card, faces: [] }]).length}>
      <summary>{card.faces.length === 1 ? 'Other side' : card.faces.length + ' other faces'}</summary>
      {card.faces.map((face, i) => <div key={face.title}>
        <strong data-preview={face.art}>{face.title}</strong>
        <div className="rulesText printedRules"><PrintedRules id={card.id} face={i + 1} rules={face.text} /></div>
      </div>)}
    </details>}
  </article>
}

export function IdentityGallery({ card, format, pick, legal }: Choice & { legal: Card[] }) {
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
  const matches = searchCards(query, eligible.filter(visible))
  // Like the catalog, explain out-of-pool or banned identities when sought by name.
  const blocked = query ? searchTitles(query, identities.filter(c =>
    c.side === card.side && c.formats.length && !legal.includes(c) && visible(c))) : []

  useLayoutEffect(() => { scroll.current!.scrollTop = 0 }, [query, faction])
  return <>
    {!fixed && <div className="identityTools">
      <div className="ws-search">
        <Glyph name="search" />
        <input ref={input} type="search" value={query} aria-label="Search identities"
          placeholder="Search identities or abilities" onChange={e => search(e.target.value)}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape' && query) { e.preventDefault(); search('') }
            if (e.key === 'Enter' && matches.length) { e.preventDefault(); pick(matches[0]) }
          }} />
        {query && <button aria-label="Clear identity search" onClick={() => { search(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button>}
      </div>
      <div className="identityFactions" role="group" aria-label="Identity faction">
        {['', ...groups].map(f => <button key={f} data-faction={f} aria-pressed={faction === f}
          onClick={() => filter(f === faction ? '' : f)}>{f ? factionName(f) : 'All'}</button>)}
      </div>
    </div>}
    <div className="identityScroll" ref={scroll} role="group" aria-label="Identities">
      <div role="status" className="identityCount">
        {fixed ? 'Change format to customize this preset.'
          : matches.length + (matches.length === 1 ? ' identity' : ' identities') + ' in ' + formats[format]}
      </div>
      {!matches.length && !blocked.length && <div className="ws-empty">
        <h3>No matching identities</h3>
        <button onClick={() => { search(''); filter('') }}>Clear search and faction</button>
      </div>}
      <div className="identityGrid">
        {[...matches, ...blocked].map(c => <IdentityTile key={c.id} card={c} format={format}
          pick={pick} selected={card === c} legal={legal.includes(c)} inspect={inspect} query={query} />)}
      </div>
    </div>
    {detail && <Modal close={() => inspect(undefined)} label={detail.title} wide>
      <Details card={detail}>
        <LegalityBadge card={detail} format={format} />
        {detail !== card && legal.includes(detail) && <button className="primary"
          onClick={() => { pick(detail); inspect(undefined) }}>Select identity</button>}
      </Details>
    </Modal>}
  </>
}

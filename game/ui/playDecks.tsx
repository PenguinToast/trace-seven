import { catalogKey } from './i18n/messages.ts'
import { opaque } from '../engine/messageFormat.ts'
import { type NativeDisabled } from './disabled.ts'
import type { Language } from './i18n/translator.ts'
import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cards, fixedList, formats, validate, type Deck } from '../catalog.ts'
import { library, sparring } from '../lists.ts'
import type { Side } from '../types.ts'
import { IdentityArt, IdentityRules } from './cards/IdentityRules.tsx'
import { cardMentions } from './cards/cardMentions.tsx'
import { deckGroup, deckGroupOrder, deckGroups, deckPlan, faction, InspectDeck, type DeckGroup, type Library } from './deckPicker.tsx'
import { deckSummary } from './deckSummary.ts'
import { FormatLabel } from './formatRules.tsx'
import { Glyph } from './icons.tsx'
import { Pagination } from './Pagination.tsx'
import { sideName } from './playerName.ts'
import { secondaryIdentity } from './cards/names.ts'
import { Details, Modal } from './shared.tsx'
import { useDeckPages } from './useDeckPages.ts'
import { deckContains, normalize, searchCards } from './workshop/search.ts'
import './playDecks.css'

type Preview = { id: string; deck: Deck; opponent?: boolean }

function DeckDetails({ id, deck, opponent, query, inspect }: Preview & {
  query?: string; inspect: (id: string) => void
}) {
  const language = useLanguage()
  const { t, names } = language
  const mention = useMemo(() => cardMentions(Object.keys(deck.cards), inspect, language), [deck.cards, inspect, language])
  const summary = deckSummary(deck, t)
  return <>
    <div className="deckAbility">
      <small>{t('Identity ability')}</small>
      {fixedList(deck.format) ? t('This teaching identity has no special ability.') :
        <IdentityRules card={cards[deck.identity]} query={query} />}
    </div>
    <div className="deckPlan">
      <small>{t(deck.plan?.trim() ? 'Game plan' : 'In this deck')}</small>
      {mention(deck.plan?.trim() ? deckPlan(summary, language) : summary)}
      {opponent && sparring[id] && <details>
        <summary>{t('How to face this deck')}</summary>
        {mention(names(t(catalogKey(sparring[id].counter))))}
      </details>}
    </div>
  </>
}

type BrowseRow = { expanded: boolean; toggle: () => void; action: ReactNode; query: string }

export function DeckPreview({ id, deck, opponent, row }: Preview & { row?: BrowseRow }) {
  const { t, card: localize } = useLanguage()
  const [detail, inspect] = useState('')
  const [open, expand] = useState(false)
  const preview = useRef<HTMLDivElement>(null)
  const card = cards[deck.identity]
  const name = library[id] ? t(catalogKey(deck.name)) : deck.name
  const identity = secondaryIdentity(name, localize(card).title, card.title)
  const subtitle = <><span className="ws-faction">{t(faction(deck))}</span>{identity && ' · ' + identity}</>
  const expanded = row ? row.expanded : open
  useLayoutEffect(() => {
    // A row near the bottom can expand below the visible part of the list.
    if (row?.expanded) preview.current?.scrollIntoView({ block: 'nearest' })
  }, [row?.expanded])
  return <div ref={preview} className="deckPreview" data-faction={card.faction}>
    <div className="deckTitle">
      <IdentityArt card={card} inspect={() => inspect(card.id)} />
      {row ? <>
        <button className="bare deckChoice" aria-expanded={expanded} onClick={row.toggle}>
          <span>
            <strong>{name} <Glyph name="chevron" /></strong>
            {subtitle}{deck.format !== 'standard' && ' · ' + t(formats[deck.format])}
          </span>
        </button>
        {row.action}
      </> : <div><h3>{name}</h3>{subtitle}</div>}
    </div>
    {!row && <div className="deckExtras">
      <button className="seatDetails bare" aria-expanded={expanded} aria-label={t('{0} details', { 0: opaque(name) })}
        onClick={() => expand(!open)}>
        <Glyph name="chevron" />{t(open ? 'Hide details' : 'Deck details')}
      </button>
      <InspectDeck id={id} deck={deck} />
    </div>}
    {expanded && <>
      <DeckDetails id={id} deck={deck} opponent={opponent} inspect={inspect} query={row?.query} />
      <div className="deckMeta">
        {row && <span>{t(deckGroups[deckGroup(id)])}</span>}
        <FormatLabel format={deck.format} />
        {row && <InspectDeck id={id} deck={deck} />}
      </div>
    </>}
    {detail && <Modal close={() => inspect('')} label={localize(cards[detail]).title} wide>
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
  disabled?: NativeDisabled
}

function indexDecks(lists: Library, language: Language) {
  const { t } = language
  return Object.entries(lists).filter(([id, d]) => library[id] || !validate(d).length)
    .map(([id, deck]) => {
      const group = deckGroup(id)
      const words = normalize([deck.name, deckGroups[group], t(deckGroups[group]), formats[deck.format], t(formats[deck.format]), deck.plan,
        library[id] && t(catalogKey(deck.name)), deck.plan && deckPlan(deck.plan, language)].join(' '))
      return { id, deck, group, words }
    })
    .sort((a, b) => deckGroupOrder.indexOf(a.group) - deckGroupOrder.indexOf(b.group))
}

export function DeckBrowser({ side, lists, selected, choose, opponent, disabled, format, workshop, close }: Choices & {
  close: () => void
}) {
  const language = useLanguage()
  const { t, quantity } = language
  const [query, search] = useState('')
  const [expanded, expand] = useState('')
  const [group, filter] = useState<DeckGroup | ''>('')
  const input = useRef<HTMLInputElement>(null)
  const index = useMemo(() => indexDecks(lists, language), [lists, language])
  const types = deckGroupOrder.filter(k => index.some(d => d.group === k))
  const terms = normalize(query).split(' ').filter(Boolean)
  const hits = index.filter(d => (!group || d.group === group) && terms.every(term =>
    d.words.includes(term) || deckContains(d.deck, term, language) || searchCards(term, [cards[d.deck.identity]], language).length))
  const { results, visible, pagination } = useDeckPages(hits, selected, query, group)
  const title = t(opponent ? 'Choose AI deck' : 'Choose deck')
  const drafts = Object.keys(lists).length - index.length
  function use(id: string) {
    if (disabled) return
    if (selected !== id) choose(id)
    close()
  }
  return createPortal(<Modal label={title} close={close}>
    <div className={'deckBrowse ' + side}>
      <div className="deckBrowseHead">
        <div>
          <h2>{title}</h2>
          <span>{t(sideName(side))}{format && ' · ' + t(formats[format]) + ' ' + t('legal')}</span>
        </div>
        {workshop && <button className="workshopLink" onClick={workshop}>{t('Deck workshop')} <Glyph name="arrow" /></button>}
      </div>
      <div className="ws-search">
        <Glyph name="search" />
        <input type="search" aria-label={t('Search decks')} placeholder={t('Name, faction, ability or card')}
          ref={input} value={query} onChange={e => search(e.target.value)} onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape' && query) { e.preventDefault(); search('') }
            if (e.key === 'Enter') {
              e.preventDefault()
              if (hits.length === 1) use(hits[0].id)
              else results.current?.querySelector<HTMLButtonElement>('.useDeck')?.focus()
            }
          }} />
        {query && <button aria-label={t('Clear deck search')} onClick={() => { search(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button>}
      </div>
      <ChoiceGroup value={group} className="deckBrowseGroups deck-modes" role="group" aria-label={t('Deck collection')}>
        {types.length > 1 && <>
          <button aria-pressed={!group} onClick={() => filter('')}>{t('All')}</button>
          {types.map(k => <button key={k} aria-pressed={group === k}
            onClick={() => filter(group === k ? '' : k)}>{t(deckGroups[k])}</button>)}
        </>}
        <span role="status">{quantity(hits.length, 'deck')}</span>
      </ChoiceGroup>
      <div className="deckResults" ref={results}>
        {!!drafts && <p>{drafts === 1 ? t('1 saved deck needs edits in the workshop.')
          : t('{n} saved decks need edits in the workshop.', { n: drafts })}</p>}
        {!hits.length && <div className="ws-empty">
          <h3>{t(index.length ? 'No matching decks' : 'No playable decks')}</h3>
          {!!index.length && <button onClick={() => { filter(''); search('') }}>{t('Show all decks')}</button>}
        </div>}
        <div className="deckChoices">
          {visible.map(({ id, deck }) => <article key={id} data-current={id === selected || undefined}>
            <DeckPreview deck={deck} id={id} opponent={opponent} row={{
              query, expanded: expanded === id, toggle: () => expand(expanded === id ? '' : id),
              action: <button className="useDeck" disabled={disabled} aria-current={id === selected || undefined}
                aria-label={t('Use') + ' ' + (library[id] ? t(catalogKey(deck.name)) : deck.name)} onClick={() => use(id)}>
                {id === selected ? <><Glyph name="check" />{t('Current')}</> : t('Use')}
              </button>,
            }} />
          </article>)}
        </div>
      </div>
      <Pagination label={t('Deck selection pages')} {...pagination} />
    </div>
  </Modal>, document.body)
}

export function ChangeDeck({ all, ...props }: Choices & { all?: boolean }) {
  const { t } = useLanguage()
  const [show, open] = useState(false)
  return <>
    {all ? <button aria-haspopup="dialog" onClick={() => open(true)}>
      <Glyph name="search" /> {t('All decks')}</button>
    : <button aria-haspopup="dialog" disabled={props.disabled} className="changeDeck"
      aria-label={t(props.opponent ? 'Change AI deck' : 'Change deck')} onClick={() => open(true)}>
      <Glyph name="swap" /> {t('Change deck')}
    </button>}
    {show && <DeckBrowser {...props} close={() => open(false)} />}
  </>
}

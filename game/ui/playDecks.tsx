import { DeckArtwork } from './cards/artwork.ts'
import { catalogKey } from './i18n/messages.ts'
import { opaque } from '../engine/messageFormat.ts'
import { type NativeDisabled } from './disabled.ts'
import { DisabledButton } from './DisabledButton.tsx'
import type { Language } from './i18n/translator.ts'
import { useLanguage } from './i18n/language.tsx'
import { memo, useCallback, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { cards, deckIssues, fixedList, type Deck } from '../catalog.ts'
import type { Message } from '../engine/messages.ts'
import { library, rebootRatings } from '../lists.ts'
import { deckGuides } from './deckGuides.ts'
import type { Side } from '../types.ts'
import { IdentityArt, IdentityRules } from './cards/IdentityRules.tsx'
import { cardMentions, messageMentions } from './cards/cardMentions.tsx'
import { deckGroup, deckGroupOrder, deckGroups, deckPlan, faction, InspectDeck, type DeckGroup, type Library } from './deckPicker.tsx'
import { DeckFilters, DeckMarks, DeckStar, useDeckFilters } from './deckFilters.tsx'
import { useRecentDeck } from './useDeckOrganization.ts'
import { DeckRule, FormatLabel } from './formatRules.tsx'
import { formatLabel } from './formatLabel.ts'
import { Glyph } from './icons.tsx'
import { Pagination } from './Pagination.tsx'
import { sideName } from './playerName.ts'
import { cardLabel, secondaryIdentity } from './cards/names.ts'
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
  const guide = deckGuides[id]
  const plan = deck.plan?.trim()
  const counter = opponent && guide?.counter
  const prose = !!((plan && !guide?.strategy) || counter)
  const mention = useMemo(() => cardMentions(prose ? Object.keys(deck.cards) : [], inspect, language),
    [prose, deck.cards, inspect, language])
  return <>
    <div className="deckAbility">
      <small>{t('Identity ability')}</small>
      {fixedList(deck.format) ? t('This teaching identity has no special ability.') :
        <IdentityRules card={cards[deck.identity]} query={query} />}
    </div>
    {(guide?.strategy || plan || counter) && <div className="deckPlan">
      {(guide?.strategy || plan) && <small>{t('Game plan')}</small>}
      {guide?.strategy ? messageMentions(guide.strategy, inspect, language) :
        plan && mention(deckPlan(plan, language))}
      {counter && <details>
        <summary>{t('How to face this deck')}</summary>
        {mention(names(t(catalogKey(counter))))}
      </details>}
    </div>}
  </>
}

type BrowseRow = { expanded: boolean; toggle: () => void; action: ReactNode; query: string; labels: string[] }

export function DeckPreview({ id, deck, opponent, row, issues, sharedRules, seat }: Preview & {
  seat?: { caption: string; change?: Choices; factions: ReactNode }
  row?: BrowseRow; issues?: Message[]; sharedRules?: boolean
}) {
  const { t, card: localize } = useLanguage(deck.format)
  const [detail, inspect] = useState('')
  // Keep the deck selector and faction buttons mounted (and focused) across
  // swaps. Only disclosure and inspection belong to the previous deck.
  const [shown, setShown] = useState(id)
  const [open, expand] = useState(false)
  if (shown !== id) {
    setShown(id)
    expand(false)
    inspect('')
  }
  const preview = useRef<HTMLDivElement>(null)
  const card = cards[deck.identity]
  const name = library[id] ? t(catalogKey(deck.name)) : deck.name
  const identity = secondaryIdentity(name, localize(card).title, card)
  // A browser translator may move text under its own wrapper. Keep each
  // optional part in an element when switching decks or sparring formats.
  const subtitle = <>
    {!seat?.factions && <span className="ws-faction">{t(faction(deck))}</span>}
    {identity && <span>{seat?.factions ? identity : ' · ' + identity}</span>}
  </>
  const expanded = row ? row.expanded : open
  useLayoutEffect(() => {
    // A row near the bottom can expand below the visible part of the list.
    if (row?.expanded) preview.current?.scrollIntoView({ block: 'nearest' })
  }, [row?.expanded])
  return <DeckArtwork format={deck.format}><div data-art-deck={deck.format} ref={preview} className="deckPreview" data-faction={card.faction}>
    <div className="deckTitle">
      <IdentityArt card={card} inspect={() => inspect(card.id)} />
      {row ? <>
        <button className="bare deckChoice" aria-expanded={expanded} onClick={row.toggle}>
          <span>
            <strong>{name} <Glyph name="chevron" /></strong>
            {subtitle}{!sharedRules && ' · ' + formatLabel(deck.format, t)}
            <DeckMarks id={id} active={row.labels} expanded={expanded} />
          </span>
        </button>
        <DeckStar id={id} name={name} />
        {row.action}
      </> : seat ? <div className="seatHeading">
        <small>{seat.caption}</small>
        <h3>{seat.change ? <ChangeDeck {...seat.change} name={name} /> : name}</h3>
        {subtitle}
      </div> : <div><h3>{name}</h3>{subtitle}</div>}
    </div>
    {seat?.factions}
    {!row && <div className="deckExtras">
      <button className="seatDetails bare" aria-expanded={expanded} aria-label={t('{0} details', { 0: opaque(name) })}
        onClick={() => expand(!open)}>
        <Glyph name="chevron" /><span>{t(open ? 'Hide details' : 'Deck details')}</span>
      </button>
      <InspectDeck id={id} deck={deck} />
    </div>}
    {!!issues?.length && (expanded || !row) && <div>
      <ul className="deckIssues"><li><DeckRule rule={issues[0]} /></li></ul>
      {expanded && issues.length > 1 && <details>
        <summary>{t('More issues ({n})', { n: issues.length - 1 })}</summary>
        <ul className="deckIssues">{issues.slice(1).map((rule, i) =>
          <li key={i}><DeckRule rule={rule} /></li>)}</ul>
      </details>}
    </div>}
    {expanded && <>
      <DeckDetails id={id} deck={deck} opponent={opponent} inspect={inspect} query={row?.query} />
      <div className="deckMeta">
        {row && <span>{t(deckGroups[deckGroup(id)])}</span>}
        {rebootRatings[id] && <span>{t('Complexity {rating}/4', { rating: rebootRatings[id] })}</span>}
        {!sharedRules && <FormatLabel format={deck.format} />}
        {row && <InspectDeck id={id} deck={deck} />}
      </div>
    </>}
    {detail && <Modal close={() => inspect('')} label={cardLabel(localize(cards[detail]).title)} wide>
      <Details card={cards[detail]} />
    </Modal>}
  </div></DeckArtwork>
}

type Choices = {
  side: Side
  lists: Library
  selected?: string
  initialGroup?: DeckGroup
  choose: (id: string) => void
  opponent?: boolean
  format?: string
  workshop?: () => void
  disabled?: NativeDisabled
}

function indexDecks(lists: Library, language: Language) {
  const { t } = language
  return Object.entries(lists)
    .map(([id, deck]) => {
      const group = deckGroup(id)
      const issues = deckIssues(deck)
      const words = normalize([deck.name, deckGroups[group], t(deckGroups[group]), deck.format, formatLabel(deck.format, t), deck.plan,
        library[id] && t(catalogKey(deck.name)), deck.plan && deckPlan(deck.plan, language)].join(' '))
      return { id, deck, group, words, issues }
    })
    .sort((a, b) => deckGroupOrder.indexOf(a.group) - deckGroupOrder.indexOf(b.group))
}

type IndexedDeck = ReturnType<typeof indexDecks>[number]

const DeckRow = memo(function DeckRow({ item, current, sharedRules, opponent, expanded, query, labels, expand, select, disabled }: {
  item: IndexedDeck; current: boolean; sharedRules: boolean; opponent?: boolean; disabled?: NativeDisabled
  expanded: boolean; query: string; labels: string[]; expand: (id: string) => void; select: (item: IndexedDeck) => void
}) {
  const { t, translate } = useLanguage()
  const { id, deck, issues } = item
  const name = library[id] ? t(catalogKey(deck.name)) : deck.name
  const action = issues.length ? <DisabledButton className="useDeck" label={name + ' · ' + t('Ineligible')}
    reason={translate(issues[0])}>{t('Ineligible')}</DisabledButton> :
    <button className="useDeck" disabled={disabled} aria-current={current || undefined}
      aria-label={t('Use') + ' ' + name} onClick={() => select(item)}>
      {current ? <><Glyph name="check" />{t('Current')}</> : t('Use')}
    </button>
  return <article data-current={current || undefined}>
    <DeckPreview deck={deck} id={id} issues={issues} sharedRules={sharedRules} opponent={opponent}
      row={{ query, labels, expanded, toggle: () => expand(expanded ? '' : id), action }} />
  </article>
})

export function DeckBrowser({ side, lists, selected, initialGroup, choose, opponent, disabled, format, workshop, close, inRoom }: Choices & {
  inRoom?: boolean
  close: () => void
}) {
  const language = useLanguage()
  const { t, quantity } = language
  const [query, search] = useState('')
  const [expanded, expand] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const index = useMemo(() => indexDecks(lists, language), [lists, language])
  const filters = useDeckFilters(index, { initialGroup, selected })
  const rememberDeck = useRecentDeck()
  const [showIssues, reveal] = useState(false)
  const blockedId = useId()
  const { available, items, labelNames } = filters
  const eligible = useMemo(() => available.filter(d => !d.issues.length).length, [available])
  const none = !eligible
  const browsing = !none || showIssues
  const { playable, blocked } = useMemo(() => {
    const terms = normalize(query).split(' ').filter(Boolean)
    const hits = terms.length ? items.filter(d => {
      const labels = normalize(labelNames(d.id).join(' '))
      return terms.every(term => d.words.includes(term) || labels.includes(term) ||
        deckContains(d.deck, term, language) || searchCards(term, [cards[d.deck.identity]], language).length)
    }) : items
    return { playable: hits.filter(d => !d.issues.length), blocked: hits.filter(d => d.issues.length) }
  }, [items, labelNames, query, language])
  const total = playable.length + blocked.length
  // Opening the ineligible group must never change the playable page.
  const { results, visible, pagination } = useDeckPages(playable, selected, query, filters.key)
  const extra = useDeckPages(showIssues ? blocked : [], undefined, query, filters.key)
  useLayoutEffect(() => {
    if (showIssues && !none) extra.results.current?.firstElementChild?.scrollIntoView({ block: 'nearest' })
  }, [showIssues, none, extra.results])
  const title = t(opponent ? 'Choose AI deck' : 'Choose deck')
  function clear() {
    filters.clear()
    search('')
    input.current?.focus()
  }
  const select = useCallback(({ id, issues }: IndexedDeck) => {
    if (disabled || issues.length) return
    if (selected !== id) choose(id)
    // A changed room deck only becomes recent when the server accepts it.
    if (!opponent && (!inRoom || selected === id)) rememberDeck(id)
    close()
  }, [disabled, selected, choose, opponent, inRoom, rememberDeck, close])
  function row(item: IndexedDeck) {
    const open = expanded === item.id
    return <DeckRow key={item.id} item={item} current={item.id === selected} sharedRules={!!format} opponent={opponent}
      expanded={open} query={open ? query : ''} labels={filters.labels} expand={expand} select={select} disabled={disabled} />
  }
  const count = none ? filters.available.length : blocked.length
  const toggle = !!count && <button className="bare deckIssuesToggle" aria-expanded={showIssues}
    aria-controls={blockedId} onClick={() => {
      if (showIssues) {
        if (none) { search(''); filters.clear() }
        if (blocked.some(d => d.id === expanded)) expand('')
      }
      reveal(!showIssues)
    }}>
    <Glyph name="chevron" />
    {t(showIssues ? 'Hide ineligible decks ({n})' : 'Show ineligible decks ({n})', { n: count })}
  </button>
  const playablePages = <Pagination label={t('Deck selection pages')} {...pagination} />
  const showBlocked = showIssues && !!blocked.length
  return createPortal(<Modal label={title} close={close}>
    <div className={'deckBrowse ' + side} data-compact={!browsing || undefined} data-empty={none || undefined}
      data-few={!showIssues && eligible <= 5 || undefined}>
      <div className="deckBrowseHead">
        <div>
          <h2>{title}</h2>
          <span>{t(sideName(side))}{format && ' · ' + formatLabel(format, t)}
            {browsing && <> · <span role="status">{quantity(showIssues ? total : playable.length, 'deck')}</span></>}
          </span>
        </div>
        {workshop && !none && <button className="workshopLink" onClick={workshop}>{t('Deck workshop')} <Glyph name="arrow" /></button>}
      </div>
      {none && <div className="deckNoPlayable">
        <h3>{t(inRoom ? 'No playable decks for this room' : 'No playable decks')}</h3>
        {workshop && <button className="primary" onClick={workshop}>{t('Build or import a deck')} <Glyph name="arrow" /></button>}
        {toggle}
      </div>}
      {browsing && <DeckFilters filters={filters}>
        <div className="ws-search">
          <Glyph name="search" />
          <input type="search" aria-label={t('Search decks')} placeholder={t('Name, faction, ability or card')}
            ref={input} value={query} onChange={e => search(e.target.value)} onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); search('') }
              if (e.key === 'Enter') {
                e.preventDefault()
                if (total === 1 && playable.length) select(playable[0])
                else if (!playable.length && blocked.length === 1) {
                  reveal(true)
                  expand(blocked[0].id)
                } else results.current?.querySelector<HTMLButtonElement>('.useDeck, .deckIssuesToggle')?.focus()
              }
            }} />
          {query && <button aria-label={t('Clear deck search')} onClick={() => { search(''); input.current?.focus() }}>
            <Glyph name="close" />
          </button>}
        </div>
      </DeckFilters>}
      <div className="deckResults" hidden={!browsing} ref={results}>
        {browsing && (!total || (!none && !playable.length)) && <div className="deckNoMatches">
          <span role="status">{!query && filters.hint ? filters.hint :
            t(total ? 'No playable decks match your filters' : 'No matching decks')}</span>
          <button onClick={clear}>{t('Clear filters')}</button>
        </div>}
        <div className="deckChoices">{visible.map(row)}</div>
        {showBlocked && playablePages}
        {!none && toggle}
        <div className="deckChoices" id={blockedId} ref={extra.results} hidden={!showBlocked}>
          {extra.visible.map(row)}
        </div>
      </div>
      {showBlocked ? <Pagination label={t('Ineligible decks')} {...extra.pagination} /> : playablePages}
    </div>
  </Modal>, document.body)
}

export function ChangeDeck({ all, name, ...props }: Choices & { all?: boolean; name?: string }) {
  const { t } = useLanguage()
  const [show, open] = useState(false)
  const label = t(props.opponent ? 'Change AI deck' : 'Change deck')
  return <>
    {all ? <button aria-haspopup="dialog" onClick={() => open(true)}>
      <Glyph name="search" /> {props.initialGroup ? t(deckGroups[props.initialGroup]) : t('All decks')}</button>
    : <button aria-haspopup="dialog" disabled={props.disabled} className="changeDeck"
      aria-label={name ? label + ' · ' + name : label} title={name ? label : undefined} onClick={() => open(true)}>
      {name ? <><span>{name}</span><Glyph name="chevron" /></> : <><Glyph name="swap" /> {t('Change deck')}</>}
    </button>}
    {show && <DeckBrowser {...props} close={() => open(false)} />}
  </>
}

import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Select } from './Select.tsx'
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react'
import { cards, formats, type Card } from '../catalog.ts'
import { Glyph } from './icons.tsx'
import { useStored } from './storage.ts'
import { byTitle, CardRow, prettify, restriction, useInspectCards, type CardActions, type CardSelection } from './workshop/cards.tsx'
import { emptyFilters, filterChips, FilterDialog, fits, SearchHelp, type Filters } from './workshop/filters.tsx'
import { searchCards, searchTitles, suggestTitle } from './workshop/search.ts'

const pool = Object.values(cards).sort(byTitle)
const batch = 48

export function DeckCatalog({ actions, openCard, counts, input, focus }: {
  actions: CardActions; counts: Record<string, number>; input: RefObject<HTMLInputElement | null>; focus: () => void
  openCard: (selection: CardSelection) => void
}) {
  const { deck } = actions
  const [query, find] = useState('')
  const [filters, setFilters] = useState(emptyFilters)
  const [sort, order] = useState('best')
  const [gallery, setGallery] = useStored('workshop-gallery', false)
  const [dialog, open] = useState('')
  // A new search starts with one batch on its first render. Quantity changes
  // don't replace the search, even with the In deck filter active.
  const view = useMemo(() => ({ query, filters, sort, deck }), [query, filters, sort, deck])
  const [expanded, expand] = useState<{ view: typeof view; limit: number }>()
  const limit = expanded?.view === view ? expanded.limit : batch
  const more = () => expand({ view, limit: limit + batch })
  const scroll = useRef<HTMLDivElement>(null)
  const anchor = useRef<Element | null>(null)
  const close = () => open('')
  const chips = filterChips(filters)
  const owned = filters.owned ? counts : null
  const side = useMemo(() => pool.filter(c => c.side === deck.side), [deck.side])
  const scope = filters.all ? pool : side
  function change(next: Filters) {
    if (filters.all && !next.all) {
      // Keep useful choices when switching pools. Drop opposite-side choices.
      next = {
        ...next,
        type: side.some(c => c.type === next.type) ? next.type : '',
        faction: side.some(c => c.faction === next.faction) ? next.faction : '',
        subtype: side.some(c => c.subtypes.includes(next.subtype)) ? next.subtype : '',
      }
    }
    setFilters(next)
  }
  const types = useMemo(() => [...new Set(scope.map(c => c.type))].sort(), [scope])
  const type = (value: string) => change({ ...filters, type: value })
  const { candidates, hits } = useMemo(() => {
    const candidates = owned ? scope.filter(c => owned[c.id] || deck.identity === c.id) : scope
    const faction = cards[deck.identity].faction
    const priority = (c: Card) => c.faction === faction ? 0 : c.faction.startsWith('neutral') ? 1 : 2
    const usable = (c: Card) => filters.all || filters.owned || !restriction(deck, c)
    const eligible = candidates.filter(usable)
    // Include restricted titles when explicitly sought. Rank them alongside
    // eligible hits so a banned exact match still beats incidental rules text.
    const named = query ? searchTitles(query, candidates.filter(c => !usable(c))) : []
    const sorted = [...eligible, ...named].sort((a, b) => priority(a) - priority(b))
    return { candidates, hits: searchCards(query, sorted) }
  }, [scope, deck, filters.all, filters.owned, owned, query])
  const { matches, suggestion } = useMemo(() => {
    const matches = hits.filter(c => fits(c, filters))
    if (sort === 'name') matches.sort(byTitle)
    if (sort === 'cost') matches.sort((a, b) => (a.cost ?? Infinity) - (b.cost ?? Infinity) || byTitle(a, b))
    return { matches, suggestion: matches.length ? undefined : suggestTitle(query, candidates.filter(c => fits(c, filters))) }
  }, [hits, candidates, filters, sort, query])
  const inspect = useInspectCards(matches, openCard)

  useLayoutEffect(() => {
    anchor.current = null
    scroll.current!.scrollTop = 0
  }, [view])

  // A layout switch can change both row height and column count. Keep the
  // same card near the top, even when switching back from a wider row.
  function switchLayout(next: boolean) {
    if (next === gallery) return
    const list = scroll.current!
    const y = list.getBoundingClientRect().top + Math.min(32, list.clientHeight / 2)
    const row = anchor.current?.getBoundingClientRect()
    if (list.scrollTop <= 1) anchor.current = null
    else if (!row || row.top > y || row.bottom < y)
      anchor.current = Array.from(list.querySelectorAll('.ws-card')).find(el => el.getBoundingClientRect().bottom >= y) ?? null
    setGallery(next)
  }
  useLayoutEffect(() => {
    const list = scroll.current!
    if (anchor.current) list.scrollTop += anchor.current.getBoundingClientRect().top - list.getBoundingClientRect().top
  }, [gallery])

  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented ||
          document.querySelector('dialog[open]') ||
          (e.target instanceof Element && e.target.closest('input,select,textarea,[contenteditable]'))) return
      e.preventDefault()
      focus()
      requestAnimationFrame(() => { input.current?.focus(); input.current?.select() })
    }
    document.addEventListener('keydown', shortcut)
    return () => document.removeEventListener('keydown', shortcut)
  }, [input, focus])

  function reset(q = '') {
    change(emptyFilters)
    order('best')
    find(q)
  }

  return <article className="panel collection" aria-label="Catalog">
    <div className="ws-tools">
      <div className="ws-search">
        <Glyph name="search" />
        <input ref={input} type="search" aria-label="Search cards" placeholder="Search cards or rules"
          value={query} onChange={e => find(e.target.value)}
          onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape') { e.preventDefault(); find('') }
            if (e.key === 'Enter' && matches.length) {
              e.preventDefault()
              inspect(matches[0])
            }
          }} />
        {query ? <button aria-label="Clear search" onClick={() => { find(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button> : <kbd>/</kbd>}
        <button aria-label="Search help" title="Search examples and shortcuts" onClick={() => open('help')}>
          <Glyph name="info" /><span>Search tips</span>
        </button>
      </div>
      <div className="ws-filters">
        <ChoiceGroup value={filters.type} className="ws-types" role="group" aria-label="Card type" data-all={filters.all}>
          {['', ...types].map(t => <button key={t} aria-pressed={filters.type === t}
            onClick={() => type(t)}>{t ? prettify(t) : 'All'}</button>)}
        </ChoiceGroup>
        <Select aria-label="Card type" value={filters.type} onChange={e => type(e.target.value)}>
          <option value="">All types</option>
          {types.map(t => <option key={t} value={t}>{prettify(t)}</option>)}
        </Select>
        <button aria-label="Filters" onClick={() => open('filters')}>
          <Glyph name="settings" /> Filters{chips.length > 0 && ' · ' + chips.length}
        </button>
      </div>
      {chips.length > 0 && <div className="ws-chips">{chips.map(([key, label]) =>
        <button key={key} aria-label={'Clear ' + label} onClick={() => change({ ...filters, [key]: emptyFilters[key] })}>
          {label}<Glyph name="close" />
        </button>
      )}</div>}
      <div className="ws-count">
        <span aria-live="polite" aria-atomic="true">{matches.length} {matches.length === 1 ? 'card' : 'cards'}
          {!filters.all && <span> · {prettify(deck.side)} · {formats[deck.format]}</span>}
        </span>
        <label className="ws-sort">Sort
          <Select aria-label="Sort cards" value={sort} onChange={e => order(e.target.value)}>
            <option value="best">{query.trim() ? 'Best match' : 'Faction first'}</option>
            <option value="name">Name A–Z</option><option value="cost">Lowest cost</option>
          </Select>
        </label>
        {[false, true].map(g => <button key={String(g)} aria-pressed={gallery === g}
          title={g ? 'Gallery view' : 'List view'} aria-label={g ? 'Gallery view' : 'List view'}
          onClick={() => switchLayout(g)}><Glyph name={g ? 'grid' : 'log'} /></button>)}
      </div>
    </div>
    <div ref={scroll} className="ws-results" data-gallery={gallery} onScroll={e => {
      const node = e.currentTarget
      if (limit < matches.length && node.scrollHeight - node.scrollTop < node.clientHeight + 250) more()
    }}>
      {!matches.length && <div className="ws-empty">
        <h3>No matching cards</h3>
        {suggestion && <button onClick={() => find(suggestion)}>Try {suggestion}</button>}
        {!filters.all && <button onClick={() => change({ ...emptyFilters, all: true })}>Search entire catalog</button>}
        <button onClick={() => reset()}>Clear search and filters</button>
      </div>}
      {matches.slice(0, limit).map(card => <CardRow key={card.id} card={card} inspect={inspect} count={counts[card.id] ?? 0} {...actions} />)}
      {limit < matches.length && <button className="ws-more" onClick={more}>More cards</button>}
    </div>
    {dialog === 'help' && <SearchHelp runner={deck.side === 'runner'} example={reset} close={close} />}
    {dialog === 'filters' && <FilterDialog hits={hits} f={filters}
      scope={prettify(deck.side) + ' · ' + formats[deck.format]} query={query} clearQuery={() => find('')}
      change={change} count={matches.length} close={close} />}
  </article>
}

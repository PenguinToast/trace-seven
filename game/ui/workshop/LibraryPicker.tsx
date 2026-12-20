import { DeckArtwork, rebootFormat } from '../cards/artwork.ts'
import { formatLabel } from '../formatLabel.ts'
import { catalogKey } from '../i18n/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import { IdentityArt } from '../cards/IdentityRules.tsx'
import { canonicalSpelling, cardLabel, secondaryIdentity } from '../cards/names.ts'
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { cards, validate } from '../../catalog.ts'
import { DeckFilters, DeckMarks, DeckStar, useDeckFilters } from '../deckFilters.tsx'
import { ManageDeckLabels } from './ManageDeckLabels.tsx'
import { visibleLimit } from '../disabled.ts'
import { deckGroup, deckGroupOrder, deckGroups, factions, type Library } from '../deckPicker.tsx'
import { FormatLabel } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { Pagination } from '../Pagination.tsx'
import { sideName } from '../playerName.ts'
import { Details, Modal } from '../shared.tsx'
import { useDeckPages } from '../useDeckPages.ts'
import { useDeckOrganization } from '../useDeckOrganization.ts'
import { DeckActions, type ManageDeck } from './DeckActions.tsx'
import { DeckLabels } from './DeckLabels.tsx'
import { deckContains, normalize } from './search.ts'
import './library.css'

const headings = {
  ...deckGroups, saved: 'Saved decks', teaching: 'Teaching decks', other: 'Other decks',
} as const

function indexDecks(all: Library, language: Language) {
  const { t } = language
  return Object.entries(all).map(([id, deck]) => {
    const { title } = rebootFormat(deck.format) ? language.withRebootNames() : language
    const group = deckGroup(id)
    const identity = cards[deck.identity]
    const needsEdits = group === 'saved' && validate(deck).length > 0
    const name = (group === 'saved' ? deck.name : t(catalogKey(deck.name))).trim() || t('Untitled deck')
    const subtitle = identity
      ? [factions[identity.faction] && t(factions[identity.faction]), secondaryIdentity(name, title(identity), identity)].filter(Boolean).join(' · ')
      : t('Choose an identity')
    const words = normalize([name, deck.name, subtitle, formatLabel(deck.format, t), deck.side, t(sideName(deck.side)), headings[group], t(headings[group]), canonicalSpelling(identity), identity?.faction,
      identity?.faction === 'haas_bioroid' ? 'hb' : '', deck.format].join(' '))
    return { id, deck, name, group, identity, needsEdits, subtitle, words }
  }).sort((a, b) => deckGroupOrder.indexOf(a.group) - deckGroupOrder.indexOf(b.group))
}

const LibraryRow = memo(function LibraryRow({ entry, labels, active, checked, current, archived, choose, inspect, archive, manage, edit }: {
  entry: ReturnType<typeof indexDecks>[number]
  labels: string; active: string[]; checked?: boolean; current: boolean; archived: boolean
  choose: (id: string) => void; inspect: (id: string) => void
  archive: (id: string, archived: boolean) => void; manage?: ManageDeck; edit: (ids: string[]) => void
}) {
  const { t } = useLanguage('')
  const { id, deck, name, identity, subtitle, needsEdits } = entry
  return <div data-art-deck={deck.format} className={'ws-library-row ' + deck.side}>
    {identity && <DeckArtwork format={deck.format}><IdentityArt card={identity} inspect={() => inspect(id)} /></DeckArtwork>}
    <button className="ws-load" onClick={() => choose(id)} aria-pressed={checked}
      aria-current={current || undefined}
      aria-description={labels || undefined}
      aria-label={[name, t(sideName(deck.side)), subtitle, formatLabel(deck.format, t), needsEdits && t('Needs edits')].filter(Boolean).join(' · ')}>
      <span>
        <strong>{name} {current && <Glyph name="check" />}</strong>
        {subtitle}
        <DeckMarks id={id} active={active} />
        {needsEdits && <b>{t('Needs edits')}</b>}
      </span>
    </button>
    <div className="ws-library-meta">
      <b><Glyph name={deck.side} /> {t(sideName(deck.side))}</b>
      <FormatLabel format={deck.format} />
    </div>
    {checked !== undefined ? <span aria-hidden="true" className="ws-selected">
      {checked && <Glyph name="check" />}
    </span> : <div className="ws-row-tools">
      {archived ? <button className="bare ws-deck-action"
        title={t('Restore deck')} aria-label={t('Restore deck') + ' ' + name}
        onClick={() => archive(id, false)}><Glyph name="undo" /></button>
        : <DeckStar id={id} name={name} />}
      {manage && <DeckActions id={id} name={name} manage={manage} labels={() => edit([id])}
        archive={archived ? undefined : () => archive(id, true)} />}
    </div>}
  </div>
})

export function LibraryPicker({ all, selected, load, create, manage, feedback, focusField, close, copies }: {
  copies?: boolean
  focusField: boolean
  all: Library
  selected: string
  load: (id: string) => void
  create: () => void
  manage: ManageDeck
  feedback?: { message: string; id?: string }
  close: () => void
}) {
  // The library spans editions independently of the active workshop draft.
  const language = useLanguage('')
  const { t, quantity } = language
  const [detail, inspect] = useState('')
  const { card } = useLanguage(all[detail]?.format)
  const [query, setQuery] = useState('')
  const [org, update] = useDeckOrganization()
  const [selecting, select] = useState<string[]>()
  const [editing, edit] = useState<string[]>()
  const [archived, announce] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const decks = useMemo(() => indexDecks(all, language), [all, language])
  const filters = useDeckFilters(decks, { library: true, copies })
  const { items, labelNames: names } = filters
  const hits = useMemo(() => {
    if (!query) return items
    const terms = normalize(query).split(' ')
    return items.filter(({ id, deck, words }) =>
      terms.every(term => words.includes(term) || names(id).some(label => normalize(label).includes(term))
        || deckContains(deck, term, language)))
  }, [query, items, names, language])
  const { results, visible, pagination } = useDeckPages(hits, selected, query, filters.key)
  // Selection survives paging and searches, but never includes a deleted deck.
  const chosen = selecting?.filter(id => all[id])
  const targets = editing?.filter(id => all[id])
  const toggle = useCallback((id: string) => select(prev => {
    const live = prev?.filter(id => all[id]) ?? []
    return live.includes(id) ? live.filter(k => k !== id) : [...live, id]
  }), [all])
  const choose = chosen ? toggle : load
  const archive = useCallback((id: string, archived: boolean) => {
    update(prev => ({ ...prev, [id]: { ...prev[id], archived } }))
    announce(archived ? id : '')
  }, [update])
  const undo = org[archived]?.archived && decks.find(deck => deck.id === archived)
  useEffect(() => announce(''), [feedback, filters.key, query])
  useEffect(() => {
    if (focusField) input.current?.focus()
  }, [focusField])

  return <Modal label={t('Deck library')} close={close}>
    <div className="ws-library">
      <div className="ws-library-title">
        <h2>{t(chosen ? 'Select decks' : copies ? 'Edit a copy' : 'Deck library')}
          <span role="status">{quantity(chosen?.length ?? hits.length, 'deck')}</span>
        </h2>
        <div>
          {!copies && <button onClick={() => { select(chosen ? undefined : []); announce('') }}>
            {t(chosen ? 'Cancel' : 'Select decks')}
          </button>}
          {chosen ? <button className="primary" aria-haspopup="dialog"
            disabled={visibleLimit(!chosen.length, 'input')} onClick={() => edit(chosen)}>
            <Glyph name="label" />{t('Edit labels')}
          </button> : <button className="primary" aria-haspopup="dialog" onClick={create}>
            <Glyph name="plus" />{t('New deck')}
          </button>}
        </div>
      </div>
      <DeckFilters filters={filters} manager={copies ? undefined : ManageDeckLabels}>
        <div className="ws-search">
          <Glyph name="search" />
          <input ref={input} type="search" aria-label={t('Search decks')} placeholder={t('Name, faction, format…')}
            value={query} onChange={e => setQuery(e.target.value)}
            onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); setQuery('') }
              if (e.key !== 'Enter') return
              e.preventDefault()
              if (hits.length === 1) choose(hits[0].id)
              else results.current?.querySelector<HTMLButtonElement>('.ws-load, .ws-empty button')?.focus()
            }} />
          {query && <button className="bare" aria-label={t('Clear deck search')} onClick={() => {
            setQuery('')
            input.current?.focus()
          }}><Glyph name="close" /></button>}
        </div>
      </DeckFilters>
      <div className="ws-library-results" ref={results}>
        {!hits.length && <div className="ws-empty">
          <h3>{t('No matching decks')}</h3>
          {!query && filters.hint && <p>{filters.hint}</p>}
          <button onClick={() => { filters.clear(); setQuery('') }}>{t('Show all decks')}</button>
        </div>}
        {(filters.ordered ? [null] : deckGroupOrder).map(group => {
          const entries = group ? visible.filter(hit => hit.group === group) : visible
          return !!entries.length && <section key={group ?? 'ordered'}>
            {group && <h3>{t(headings[group])}</h3>}
            {entries.map(entry => <LibraryRow key={entry.id} entry={entry} labels={names(entry.id).join(', ')} active={filters.labels}
              checked={chosen?.includes(entry.id)} current={!chosen && selected === entry.id} archived={filters.scope === 'archived'}
              choose={choose} inspect={inspect} archive={archive} manage={copies ? undefined : manage} edit={edit} />)}
          </section>
        })}
      </div>
      <Pagination label={t('Deck library pages')} {...pagination} />
      {undo ? <div className="ws-library-status" role="status">
        <Glyph name="archives" /><span>{t('Archived')} · {undo.name}</span>
        <button className="bare" onClick={() => archive(undo.id, false)}>{t('Undo')}</button>
      </div> : !chosen && feedback && <div className="ws-library-status" role="status">
        <Glyph name="check" /><span>{feedback.message}</span>
        {feedback.id && all[feedback.id] && feedback.id !== selected &&
          <button className="bare" onClick={() => load(feedback.id!)}>{t('Open')} <Glyph name="arrow" /></button>}
      </div>}
      {!!targets?.length && <DeckLabels ids={targets}
        title={targets.length === 1 ? decks.find(d => d.id === targets[0])!.name : quantity(targets.length, 'deck')}
        close={() => edit(undefined)} saved={() => { edit(undefined); select(undefined) }} />}
      {all[detail] && <DeckArtwork format={all[detail].format}><Modal close={() => inspect('')} label={cardLabel(card(cards[all[detail].identity]).title)} wide>
        <Details card={cards[all[detail].identity]} />
      </Modal></DeckArtwork>}
    </div>
  </Modal>
}

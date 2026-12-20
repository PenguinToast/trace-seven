import { DeckArtwork, rebootFormat } from '../cards/artwork.ts'
import { formatLabel } from '../formatLabel.ts'
import { catalogKey } from '../i18n/messages.ts'
import type { Language } from '../i18n/translator.ts'
import { useLanguage } from '../i18n/language.tsx'
import { IdentityArt } from '../cards/IdentityRules.tsx'
import { canonicalSpelling, cardLabel, secondaryIdentity } from '../cards/names.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards, validate } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import { deckGroup, deckGroupOrder, deckGroups, factions, type Library } from '../deckPicker.tsx'
import { FormatLabel } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { Pagination } from '../Pagination.tsx'
import { sideName } from '../playerName.ts'
import { Details, Modal } from '../shared.tsx'
import { useDeckPages } from '../useDeckPages.ts'
import { DeckActions, type ManageDeck } from './DeckActions.tsx'
import { deckContains, normalize } from './search.ts'
import './library.css'

const headings = {
  ...deckGroups, saved: 'Saved decks', teaching: 'Teaching decks', other: 'Other decks',
} as const

function indexDecks(all: Library, language: Language) {
  const { t } = language
  return Object.entries(all).map(([id, deck]) => {
    const { card: localize } = rebootFormat(deck.format) ? language.withRebootNames() : language
    const group = deckGroup(id)
    const identity = cards[deck.identity]
    const needsEdits = group === 'saved' && validate(deck).length > 0
    const name = (group === 'saved' ? deck.name : t(catalogKey(deck.name))).trim() || t('Untitled deck')
    const subtitle = identity
      ? [factions[identity.faction] && t(factions[identity.faction]), secondaryIdentity(name, localize(identity).title, identity)].filter(Boolean).join(' · ')
      : t('Choose an identity')
    const words = normalize([name, deck.name, subtitle, formatLabel(deck.format, t), deck.side, t(sideName(deck.side)), headings[group], t(headings[group]), canonicalSpelling(identity), identity?.faction,
      identity?.faction === 'haas_bioroid' ? 'hb' : '', deck.format].join(' '))
    return { id, deck, name, group, identity, needsEdits, subtitle, words }
  }).sort((a, b) => deckGroupOrder.indexOf(a.group) - deckGroupOrder.indexOf(b.group))
}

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
  const [side, setSide] = useState<Side | ''>('')
  const input = useRef<HTMLInputElement>(null)
  const decks = useMemo(() => indexDecks(all, language), [all, language])
  const terms = normalize(query).split(' ')
  const hits = decks.filter(({ deck, words }) =>
    (!side || deck.side === side) && terms.every(term => words.includes(term) || deckContains(deck, term, language)))
  const { results, visible, pagination } = useDeckPages(hits, selected, query, side)
  useEffect(() => {
    if (focusField) input.current?.focus()
  }, [focusField])

  return <Modal label={t('Deck library')} close={close}>
    <div className="ws-library">
      <div className="ws-library-title">
        <h2>{t(copies ? 'Edit a copy' : 'Deck library')} <span role="status">{quantity(hits.length, 'deck')}</span></h2>
        <button className="primary" aria-haspopup="dialog" onClick={create}><Glyph name="plus" /> {t('New deck')}</button>
      </div>
      <div className="ws-library-filters">
        <div className="ws-search">
          <Glyph name="search" />
          <input ref={input} type="search" aria-label={t('Search decks')} placeholder={t('Name, faction, format…')}
            value={query} onChange={e => setQuery(e.target.value)}
            onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && query) { e.preventDefault(); setQuery('') }
              if (e.key !== 'Enter') return
              e.preventDefault()
              if (hits.length === 1) load(hits[0].id)
              else results.current?.querySelector<HTMLButtonElement>('.ws-load, .ws-empty button')?.focus()
            }} />
          {query && <button className="bare" aria-label={t('Clear deck search')} onClick={() => {
            setQuery('')
            input.current?.focus()
          }}><Glyph name="close" /></button>}
        </div>
        {!copies && <ChoiceGroup value={side} className="segments" role="group" aria-label={t('Deck side')}>
          {(['', 'corp', 'runner'] as const).map(s =>
            <button key={s} className={s} aria-pressed={s === side} onClick={() => setSide(s)}>
              {t(s ? sideName(s) : 'Both')}
            </button>)}
        </ChoiceGroup>}
      </div>
      <div className="ws-library-results" ref={results}>
        {!hits.length && <div className="ws-empty">
          <h3>{t('No matching decks')}</h3>
          <button onClick={() => { setSide(''); setQuery('') }}>{t('Show all decks')}</button>
        </div>}
        {deckGroupOrder.map(group => {
          const entries = visible.filter(hit => hit.group === group)
          return !!entries.length && <section key={group}>
            <h3>{t(headings[group])}</h3>
            {entries.map(({ id, deck, name, identity, subtitle, needsEdits }) =>
              <div key={id} data-art-deck={deck.format} className={'ws-library-row ' + deck.side}>
                {identity && <DeckArtwork format={deck.format}><IdentityArt card={identity} inspect={() => inspect(id)} /></DeckArtwork>}
                <button className="ws-load" onClick={() => load(id)} aria-current={selected === id || undefined}
                  aria-label={[name, t(sideName(deck.side)), subtitle, formatLabel(deck.format, t), needsEdits && t('Needs edits')].filter(Boolean).join(' · ')}>
                  <span>
                    <strong>{name} {selected === id && <Glyph name="check" />}</strong>
                    {subtitle}
                    {needsEdits && <b>{t('Needs edits')}</b>}
                  </span>
                </button>
                <div className="ws-library-meta">
                  <b><Glyph name={deck.side} /> {t(sideName(deck.side))}</b>
                  <FormatLabel format={deck.format} />
                </div>
                {!copies && <DeckActions id={id} name={name} manage={manage} />}
              </div>)}
          </section>
        })}
      </div>
      <Pagination label={t('Deck library pages')} {...pagination} />
      {feedback && <div className="ws-library-status" role="status">
        <Glyph name="check" /><span>{feedback.message}</span>
        {feedback.id && all[feedback.id] && feedback.id !== selected &&
          <button className="bare" onClick={() => load(feedback.id!)}>{t('Open')} <Glyph name="arrow" /></button>}
      </div>}
      {all[detail] && <DeckArtwork format={all[detail].format}><Modal close={() => inspect('')} label={cardLabel(card(cards[all[detail].identity]).title)} wide>
        <Details card={cards[all[detail].identity]} />
      </Modal></DeckArtwork>}
    </div>
  </Modal>
}

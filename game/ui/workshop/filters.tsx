import { visibleLimit } from '../disabled.ts'
import { catalogKey, type Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { type Card, cardFactions, cardSets, setNames } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { factionName, prettify, typeLabel } from '../cards/labels.ts'
import { normalize, searchFields } from './search.ts'
import './filters.css'

export const emptyFilters = { type: '', faction: '', subtype: '', set: '', cost: '', owned: false, all: false }
export type Filters = typeof emptyFilters
export function fits(c: Card, f: Filters) {
  return (!f.type || c.type === f.type) &&
    (!f.faction || cardFactions(c).includes(f.faction)) &&
    (!f.subtype || c.subtypes.includes(f.subtype)) &&
    (!f.set || cardSets(c).includes(f.set)) &&
    (!f.cost || c.cost !== null && c.cost <= Number(f.cost))
}

export function filterChips(f: Filters, t: Translate): [keyof Filters, string][] {
  const chips: [keyof Filters, string][] = []
  if (f.all) chips.push(['all', t('Entire catalog')])
  if (f.owned) chips.push(['owned', t('In deck')])
  for (const facet of facets)
    if (f[facet]) chips.push([facet, facetName(facet, f[facet], f.all, t)])
  if (f.cost) chips.push(['cost', t('Cost') + ' ≤ ' + f.cost])
  return chips
}

const facets = ['faction', 'subtype', 'set'] as const
type Facet = (typeof facets)[number]

function facetName(facet: Facet, id: string, all: boolean, t: Translate) {
  if (!id) return t('Any')
  if (facet === 'subtype') return typeLabel(id, t)
  if (facet === 'set') return t(catalogKey(setNames[id] ?? prettify(id)))
  if (all && id.startsWith('neutral')) return t(catalogKey(prettify(id)))
  return t(factionName(id))
}

// Count the cards each choice would show, keeping every other filter in place.
function facetChoices(hits: Card[], f: Filters, facet: Facet, t: Translate, locale: string) {
  const other = { ...f, [facet]: '' }
  const counts = new Map<string, number>([['', 0], [f[facet], 0]])
  for (const card of hits) {
    if (!fits(card, other)) continue
    counts.set('', counts.get('')! + 1)
    for (const id of facet === 'subtype' ? card.subtypes : facet === 'set' ? cardSets(card) : cardFactions(card))
      counts.set(id, (counts.get(id) ?? 0) + 1)
  }
  return [...counts].map(([id, count]) =>
    ({ id, count, name: id ? facetName(facet, id, f.all, t) : t(`Any ${facet}` as const) })
  ).sort((a, b) => !a.id ? -1 : !b.id ? 1 : a.name.localeCompare(b.name, locale))
}

type Props = {
  hits: Card[]; scope: string; query: string; clearQuery: () => void
  f: Filters; change: (value: Filters) => void; count: number; close: () => void
}

export function FilterDialog({ hits, scope, query, clearQuery, f, change, count, close }: Props) {
  const { t, quantity, locale } = useLanguage()
  const [facet, browse] = useState<Facet>(facets.find(key => f[key]) ?? 'faction')
  const [text, search] = useState('')
  const needle = normalize(text).replaceAll(' ', '')
  const choices = facetChoices(hits, f, facet, t, locale).filter(({ id, name }) =>
    !id || !needle || [name, id].some(value => normalize(value).replaceAll(' ', '').includes(needle)))
  const select = (id: string) => change({ ...f, [facet]: id })
  return <Modal label={t('Card filters')} close={close}>
    <div className="ws-refine">
      <header>
        <h2>{t('Card filters')}</h2>
        <span>{f.all ? t('Both sides · All formats') : scope}</span>
        {(query || f.type) && <div className="ws-refine-context">
          {f.type && <button aria-label={t('Clear type')} onClick={() => change({ ...f, type: '' })}>
            {typeLabel(f.type, t)}<Glyph name="close" />
          </button>}
          {query && <button aria-label={t('Clear card search')} title={query} onClick={clearQuery}>
            <span>“{query}”</span><Glyph name="close" />
          </button>}
        </div>}
      </header>
      <div className="ws-facets" role="group" aria-label={t('Filter by')}>
        {facets.map(key => <button key={key} aria-pressed={key === facet}
          onClick={() => { browse(key); search('') }}>
          {t(catalogKey(prettify(key)))}
          <span data-selected={!!f[key]}>{facetName(key, f[key], f.all, t)}</span>
        </button>)}
      </div>
      <section key={facet} className="ws-facet">
        {facet === 'subtype' && <div className="ws-search">
          <Glyph name="search" />
          <input aria-label={t('Find a subtype')} type="search" placeholder={t('Find a subtype')} value={text}
            onChange={e => search(e.target.value)} onKeyDown={e => {
              if (e.nativeEvent.isComposing) return
              if (e.key === 'Escape' && text) { e.preventDefault(); search('') }
              if (e.key === 'Enter' && needle && choices[1]) { e.preventDefault(); select(choices[1].id) }
            }} />
          {text && <button aria-label={t('Clear search')} onClick={() => search('')}><Glyph name="close" /></button>}
        </div>}
        <div className="ws-choices" key={text} role="radiogroup" aria-label={t(catalogKey(prettify(facet)))}>
          {choices.map(({ id, count, name }) => <label key={id} data-faction={facet === 'faction' && id || undefined}>
            <input type="radio" name={facet} checked={id === f[facet]} onChange={() => select(id)}
              aria-label={name} aria-description={quantity(count, 'card')} />
            <span>{name}</span><b>{count}</b>
          </label>)}
          {choices.length === 1 && <p>{facet === 'subtype' ? t('No matching subtypes') : t('No matching cards')}</p>}
        </div>
      </section>
      <div className="ws-limits">
        <label>{t('Maximum cost')}
          <input type="number" inputMode="numeric" min="0" placeholder={t('Any')} value={f.cost}
            onChange={e => change({ ...f, cost: e.target.value })} />
          <Glyph name="credits" />
        </label>
        <label><input type="checkbox" checked={f.owned} onChange={e => change({ ...f, owned: e.target.checked })} />{t('Only cards in my deck')}</label>
        <label><input type="checkbox" checked={f.all} onChange={e => change({ ...f, all: e.target.checked })} />{t('Entire catalog, including banned cards')}</label>
      </div>
      <footer>
        <button disabled={visibleLimit(!text && !Object.values(f).some(Boolean), 'selection')}
          onClick={() => { search(''); change(emptyFilters) }}>{t('Clear filters')}</button>
        <button className="primary" aria-live="polite" onClick={close}>{t('Show')} {quantity(count, 'card')}</button>
      </footer>
    </div>
  </Modal>
}

export function SearchHelp({ runner, example, close }: { runner: boolean; example: (s: string) => void; close: () => void }) {
  const language = useLanguage()
  const { t, locale } = language
  const fields = searchFields(language)
  const { size, ...stats } = fields
  const examples = runner
    ? [locale === 'en' ? 'criminal decoder' : t('Criminal') + ' ' + t('decoder'),
      locale === 'en' ? 'event "gain 9 credits"' : t('event') + ' ' + fields.cost + '=5',
      t('icebreaker') + ' ' + fields.cost + '<=3']
    : [locale === 'en' ? 'nbn tag' : t('NBN') + ' ' + t('Tag'),
      t('barrier') + ' ' + fields.cost + '<=3', t('agenda') + ' ' + fields.points + '=2']
  return <Modal label={t('Search help')} close={close}>
    <h2>{t('Find a card')}</h2>
    <p>{t('Combine words from a card’s name, rules, faction, type, subtype or set. Use quotes to keep words together. Try one of these searches.')}</p>
    <div className="list">{examples.map(q => <button key={q} onClick={() => { example(q); close() }}>{q}</button>)}</div>
    <p>{t('Compare these values')} <code>{Object.values(stats).join(', ')}</code> · <code>= &lt; &gt; &lt;= &gt;=</code>.
      {' '}{t('Identity')} · <code>{size}=40</code>, <code>{fields.influence}=17</code>.</p>
    <p>{t('Search by name to see why a card can’t go in your deck. Use Filters to browse both sides and all formats.')}</p>
    <p><kbd>/</kbd> {t('Search')} · <kbd>Enter</kbd> {t('Inspect the top result')} · <kbd>Esc</kbd> {t('Clear search')}</p>
  </Modal>
}

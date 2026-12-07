import type { Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import type { Card } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { factionName, prettify, typeLabel } from './cards.tsx'
import { normalize } from './search.ts'
import './filters.css'

export const emptyFilters = { type: '', faction: '', subtype: '', set: '', cost: '', owned: false, all: false }
export type Filters = typeof emptyFilters
export function fits(c: Card, f: Filters) {
  return (!f.type || c.type === f.type) &&
    (!f.faction || c.faction === f.faction) &&
    (!f.subtype || c.subtypes.includes(f.subtype)) &&
    (!f.set || c.set === f.set) &&
    (!f.cost || c.cost !== null && c.cost <= Number(f.cost))
}

export function filterChips(f: Filters, t: Translate): [keyof Filters, string][] {
  const chips: [keyof Filters, string][] = []
  if (f.all) chips.push(['all', t('Entire catalog')])
  if (f.owned) chips.push(['owned', t('In deck')])
  if (f.faction) chips.push(['faction', facetName('faction', f.faction, f.all)])
  if (f.subtype) chips.push(['subtype', prettify(f.subtype)])
  if (f.set) chips.push(['set', prettify(f.set)])
  if (f.cost) chips.push(['cost', t('Cost') + ' ≤ ' + f.cost])
  return chips
}

const facets = ['faction', 'subtype', 'set'] as const
type Facet = (typeof facets)[number]

function facetName(facet: Facet, id: string, all: boolean) {
  if (!id) return 'Any'
  if (facet !== 'faction' || (id.startsWith('neutral') && all)) return prettify(id)
  return factionName(id)
}

// Count the cards each choice would show, keeping every other filter in place.
function facetChoices(hits: Card[], f: Filters, facet: Facet) {
  const other = { ...f, [facet]: '' }
  const counts = new Map<string, number>([['', 0], [f[facet], 0]])
  for (const card of hits) {
    if (!fits(card, other)) continue
    counts.set('', counts.get('')! + 1)
    for (const id of facet === 'subtype' ? card.subtypes : [card[facet]])
      counts.set(id, (counts.get(id) ?? 0) + 1)
  }
  return [...counts].map(([id, count]) =>
    ({ id, count, name: id ? facetName(facet, id, f.all) : 'Any ' + facet })
  ).sort((a, b) => !a.id ? -1 : !b.id ? 1 : a.name.localeCompare(b.name))
}

type Props = {
  hits: Card[]; scope: string; query: string; clearQuery: () => void
  f: Filters; change: (value: Filters) => void; count: number; close: () => void
}

export function FilterDialog({ hits, scope, query, clearQuery, f, change, count, close }: Props) {
  const { t } = useLanguage()
  const [facet, browse] = useState<Facet>(facets.find(key => f[key]) ?? 'faction')
  const [text, search] = useState('')
  const needle = normalize(text).replaceAll(' ', '')
  const choices = facetChoices(hits, f, facet).filter(({ id, name }) =>
    !id || !needle || normalize(name).replaceAll(' ', '').includes(needle))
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
          {t(prettify(key))}
          <span data-selected={!!f[key]}>{t(facetName(key, f[key], f.all))}</span>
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
        <div className="ws-choices" key={text} role="radiogroup" aria-label={t(prettify(facet))}>
          {choices.map(({ id, count, name }) => <label key={id} data-faction={facet === 'faction' && id || undefined}>
            <input type="radio" name={facet} checked={id === f[facet]} onChange={() => select(id)}
              aria-label={t(name)} aria-description={count + ' ' + t(count === 1 ? 'card' : 'cards')} />
            <span>{t(name)}</span><b>{count}</b>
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
        <button disabled={!text && !Object.values(f).some(Boolean)}
          onClick={() => { search(''); change(emptyFilters) }}>{t('Clear filters')}</button>
        <button className="primary" aria-live="polite" onClick={close}>{t('Show')} {count} {t(count === 1 ? 'card' : 'cards')}</button>
      </footer>
    </div>
  </Modal>
}

export function SearchHelp({ runner, example, close }: { runner: boolean; example: (s: string) => void; close: () => void }) {
  const { t } = useLanguage()
  const examples = runner
    ? ['criminal decoder', 'event "gain 9 credits"', 'icebreaker cost<=3']
    : ['nbn tag', 'barrier cost<=3', 'agenda points=2']
  return <Modal label={t('Search help')} close={close}>
    <h2>{t('Find a card')}</h2>
    <p>{t('Combine words from a card’s name, rules, faction, type, subtype or set. Use quotes to keep words together. Try one of these searches.')}</p>
    <div className="list">{examples.map(q => <button key={q} onClick={() => { example(q); close() }}>{q}</button>)}</div>
    <p>{t('Compare these values')} <code>cost, strength, influence, points, advancement, trash, MU</code> · <code>= &lt; &gt; &lt;= &gt;=</code>.
      {' '}{t('Identity')} · <code>size=40</code>, <code>influence=17</code>.</p>
    <p>{t('Search by name to see why a card can’t go in your deck. Use Filters to browse both sides and all formats.')}</p>
    <p><kbd>/</kbd> {t('Search')} · <kbd>Enter</kbd> {t('Inspect the top result')} · <kbd>Esc</kbd> {t('Clear search')}</p>
  </Modal>
}

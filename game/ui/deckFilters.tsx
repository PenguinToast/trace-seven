import { useMemo, useState, type ReactNode } from 'react'
import { cards } from '../catalog.ts'
import { deckLabelKey } from '../deckOrganization.ts'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Select } from './Select.tsx'
import { rebootFormat } from './cards/artwork.ts'
import { factionName } from './cards/labels.ts'
import { defaultFilters, factionOf, familyOf, filterDecks, labelNames, scopes, sorts, type Entry, type Filters } from './deckFilterModel.ts'
import { deckGroupOrder, deckGroups, type DeckGroup } from './deckPicker.tsx'
import { familyLabel } from './formatLabel.ts'
import { useLanguage } from './i18n/language.tsx'
import { catalogKey } from './i18n/messages.ts'
import { Glyph } from './icons.tsx'
import { Modal } from './shared.tsx'
import { useDeckOrganization } from './useDeckOrganization.ts'
import './deckFilters.css'

export function useDeckFilters<T extends Entry>(entries: T[], { library, copies, initialGroup, selected }: {
  library?: boolean; copies?: boolean; initialGroup?: DeckGroup; selected?: string
}) {
  const [org] = useDeckOrganization()
  const language = useLanguage('')
  const { t, locale } = language
  const [filters, set] = useState<Filters>(() => ({ ...defaultFilters, source: initialGroup ?? '' }))
  const compare = useMemo(() => new Intl.Collator(locale, { numeric: true }).compare, [locale])
  const availableLabels = useMemo(() => labelNames(Object.values(org).flatMap(m => m.labels ?? [])).sort(compare), [org, compare])
  const options = useMemo(() => ({
    groups: deckGroupOrder.filter(g => entries.some(entry => entry.group === g)),
    factions: [...new Set(entries.map(factionOf))].filter(Boolean),
    families: library ? [...new Set(entries.map(familyOf))] : [],
  }), [entries, library])
  const results = useMemo(() => {
    function title({ group, deck }: Entry) {
      if (filters.sort === 'identity') {
        const l = rebootFormat(deck.format) ? language.withRebootNames() : language
        return cards[deck.identity] ? l.card(cards[deck.identity]).title : ''
      }
      return group === 'saved' ? deck.name : t(catalogKey(deck.name))
    }
    return filterDecks(entries, org, filters, selected, (a, b) => compare(title(a), title(b)))
  }, [entries, org, filters, selected, language, t, compare])
  // Keep active chips removable even after the last assignment is deleted.
  const choices = useMemo(() => labelNames([
    ...entries.flatMap(({ id }) => org[id]?.labels ?? []), ...filters.labels,
  ]).sort(compare), [entries, org, filters.labels, compare])
  const hint = !results.emptyScope ? '' : filters.scope === 'favorites' ? t('Star a deck to add it to Favorites.')
    : filters.scope === 'recent' ? t('Choose a deck for a match to see it here.') : ''
  const change = (update: Partial<Filters>) => set(prev => ({ ...prev, ...update }))
  return {
    ...filters, ...results, ...options, hint, choices, availableLabels, org, library, copies,
    key: JSON.stringify(filters), change, clear: () => set(defaultFilters),
  }
}

type FilterView = ReturnType<typeof useDeckFilters>
const colors = ['#74edcc', '#ffb478', '#bca4ff', '#ffdf84', '#84c9ff', '#ff92ae']
export function LabelMark({ name }: { name: string }) {
  let hash = 0
  for (const ch of deckLabelKey(name)) hash = (hash * 31 + ch.codePointAt(0)!) >>> 0
  return <span className="orgMark" title={name}>
    <i aria-hidden="true" style={{ background: colors[hash % colors.length] }} /><bdi>{name}</bdi>
  </span>
}

export function DeckMarks({ id, active, expanded }: { id: string; active: string[]; expanded?: boolean }) {
  const [org] = useDeckOrganization()
  const assigned = org[id]?.labels
  if (!assigned?.length) return null
  const keys = active.map(deckLabelKey)
  const isActive = (name: string) => keys.includes(deckLabelKey(name))
  const names = [...assigned.filter(isActive), ...assigned.filter(name => !isActive(name))]
  const visible = expanded ? names : names.slice(0, 2)
  const more = names.slice(visible.length)
  return <span className="orgMarks" data-expanded={expanded || undefined}>
    {visible.map(name => <LabelMark key={name} name={name} />)}
    {!!more.length && <span title={more.join(', ')} aria-label={more.join(', ')}>+{more.length}</span>}
  </span>
}

export function DeckStar({ id, name }: { id: string; name: string }) {
  const [org, update] = useDeckOrganization()
  const { t } = useLanguage()
  const starred = !!org[id]?.favorite
  const action = t(starred ? 'Remove from favorites' : 'Add to favorites')
  return <button className="bare orgStar" type="button" aria-pressed={starred} aria-label={action + ' · ' + name}
    title={action} onClick={() => update(prev => ({ ...prev, [id]: { ...prev[id], favorite: !prev[id]?.favorite } }))}>
    <Glyph name="star" />
  </button>
}

function ToggleLabel({ name, filters: f }: { name: string; filters: FilterView }) {
  const key = deckLabelKey(name)
  const others = f.labels.filter(n => deckLabelKey(n) !== key)
  const active = others.length < f.labels.length
  return <button className="orgChip" aria-pressed={active} onClick={() => f.change({ labels: active ? others : [...others, name] })}>
    <LabelMark name={name} />{active && <Glyph name="check" />}
  </button>
}

function LabelDialog({ filters: f, close }: { filters: FilterView; close: () => void }) {
  const { t } = useLanguage()
  const [query, find] = useState('')
  const names = f.choices.filter(n => deckLabelKey(n).includes(deckLabelKey(query)))
  return <Modal label={t('Labels')} close={close}>
    <div className="orgSheet">
      <h2>{t('Labels')}</h2>
      <p>{t('Match all selected labels')}</p>
      <input type="search" placeholder={t('Search labels')} aria-label={t('Search labels')}
        value={query} onChange={e => find(e.target.value)}
        onKeyDown={e => { if (e.key === 'Escape' && query && !e.nativeEvent.isComposing) { e.preventDefault(); find('') } }} />
      <div className="orgLabelList">
        {names.map(name => <ToggleLabel key={name} name={name} filters={f} />)}
        {!names.length && <p role="status">{t('No matching labels')}</p>}
      </div>
      <div className="orgActions">
        <button onClick={() => f.change({ labels: [] })}>{t('Clear labels')}</button>
        <button className="primary" onClick={close}>{t('Done')}</button>
      </div>
    </div>
  </Modal>
}

function Facet({ title, value, options, change }: {
  title: string; value: string; options: [string, string][]; change: (value: string) => void
}) {
  return <label>{title}
    <Select aria-label={title} value={value} onChange={e => change(e.target.value)}>
      {options.map(([key, text]) => <option key={key} value={key}>{text}</option>)}
    </Select>
  </label>
}

export function DeckFilters({ filters: f, children }: { filters: FilterView; children: ReactNode }) {
  const { t } = useLanguage()
  const [advanced, show] = useState(false)
  const [labels, openLabels] = useState(false)
  const archived = f.scope === 'archived'
  const fields = [
    archived ? t('Archived') : f.source && t(deckGroups[f.source]),
    f.side && t(f.side === 'corp' ? 'Corp' : 'Runner'),
    f.faction && t(factionName(f.faction)), f.family && familyLabel(f.family, t),
    f.sort !== 'default' && t(sorts[f.sort]),
  ].filter(Boolean)
  const labelButton = <button className="orgMore" aria-haspopup="dialog" onClick={() => openLabels(true)}>
    <Glyph name="label" />{t('Labels')}{f.labels.length ? ' · ' + f.labels.length : ''}
  </button>
  // Promote additional selected labels but don't swap button positions on each tap.
  const quick = useMemo(() => {
    const keys = labelNames([...f.labels.slice(0, 2), ...f.choices.slice(0, 2)]).slice(0, 2).map(deckLabelKey)
    return f.choices.filter(n => keys.includes(deckLabelKey(n)))
  }, [f.choices, f.labels])
  function scope(next: Filters['scope']) {
    f.change({ scope: next, source: '', sort: next === 'recent' ? 'default' : f.sort })
  }
  // A preset shortcut opens a restricted source. Keep All decks visibly
  // available as a way back to the full collection.
  const tab = f.scope === 'all' && f.source ? undefined : f.scope
  return <div className="orgFilters">
    <ChoiceGroup className="orgScopes" value={tab} role="group" aria-label={t('Filter by')}>
      {(Object.keys(scopes) as (keyof typeof scopes)[]).map(key =>
        <button key={key} aria-pressed={key === tab} onClick={() => scope(key)}>{t(scopes[key])}</button>)}
    </ChoiceGroup>
    <div className="orgToolbar">
      {children}
      <button className="orgTrigger" aria-haspopup="dialog" aria-label={t('Filters')}
        aria-description={fields.join(' · ') || undefined}
        title={[...fields, ...f.labels].join(' · ') || t('Filters')}
        data-active={!!fields.length || undefined} onClick={() => show(true)}>
        <Glyph name="settings" /><span>{fields[0] || t('Filters')}</span>
        {fields.length > 1 && '+' + (fields.length - 1)}
        {!!f.labels.length && <b className="orgCompact">· {f.labels.length}</b>}
      </button>
    </div>
    {!!f.choices.length && <div className="orgLabels" role="group" aria-label={t('Match all selected labels')}>
      {quick.map(name => <ToggleLabel name={name} key={name} filters={f} />)}
      {labelButton}
      {!!f.labels.length && <button className="bare" title={t('Clear labels')} aria-label={t('Clear labels')}
        onClick={() => f.change({ labels: [] })}><Glyph name="close" /></button>}
    </div>}
    {advanced && <Modal label={t('Filters')} close={() => show(false)}>
      <div className="orgSheet">
        <h2>{t('Filters')}</h2>
        <div className="orgFacets">
          <Facet title={t('Source')} value={archived ? 'archived' : f.scope === 'saved' ? 'saved' : f.source}
            options={[[ '', t('All decks') ], ['saved', t('My decks')],
              ...f.groups.filter(g => g !== 'saved').map((g): [string, string] => [g, t(deckGroups[g])]),
              ...(f.library && !f.copies ? [['archived', t('Archived')] as [string, string]] : [])]}
            change={value => {
              if (value === 'archived') scope('archived')
              else if (value === 'saved' && (f.scope === 'all' || archived)) scope('saved')
              else f.change({ scope: f.scope === 'saved' || archived ? 'all' : f.scope, source: value as Filters['source'] })
            }} />
          <Facet title={t('Faction')} value={f.faction} change={faction => f.change({ faction })}
            options={[['', t('Any')], ...f.factions.map((g): [string, string] => [g, t(factionName(g))])]} />
          {f.library && !f.copies && <Facet title={t('Deck side')} value={f.side} change={side => f.change({ side })}
            options={[['', t('Both')], ['corp', t('Corp')], ['runner', t('Runner')]]} />}
          {f.library && <Facet title={t('Format')} value={f.family} change={family => f.change({ family })}
            options={[['', t('Any')], ...f.families.map((g): [string, string] => [g, familyLabel(g, t)])]} />}
          <Facet title={t('Sort decks')} value={f.sort} change={sort => f.change({ sort: sort as Filters['sort'] })}
            options={Object.entries(sorts).map(([key, text]) => [key, t(text)])} />
          {!!f.choices.length && labelButton}
        </div>
        <div className="orgActions">
          <button onClick={f.clear}>{t('Clear filters')}</button>
          <button className="primary" onClick={() => show(false)}>{t('Done')}</button>
        </div>
      </div>
    </Modal>}
    {labels && <LabelDialog filters={f} close={() => openLabels(false)} />}
  </div>
}

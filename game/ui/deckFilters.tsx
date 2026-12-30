import { useCallback, useMemo, useState, type ComponentType, type ReactNode } from 'react'
import { cards } from '../catalog.ts'
import { deckLabelKey, deckLabelPalette, type LabelCatalog } from '../deckOrganization.ts'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Select } from './Select.tsx'
import { rebootFormat } from './cards/artwork.ts'
import { factionName } from './cards/labels.ts'
import { defaultFilters, factionOf, familyOf, filterDecks, labelNames, liveFilters, scopes, sorts, type Entry, type Filters } from './deckFilterModel.ts'
import { deckGroupOrder, deckGroups, type DeckGroup } from './deckPicker.tsx'
import { familyLabel } from './formatLabel.ts'
import { useLanguage } from './i18n/language.tsx'
import { catalogKey } from './i18n/messages.ts'
import { Glyph } from './icons.tsx'
import { dismissMenu, Modal } from './shared.tsx'
import { useDeckOrganization } from './useDeckOrganization.ts'
import './deckFilters.css'

export function useLabelIds() {
  const [, , catalog] = useDeckOrganization()
  const { locale } = useLanguage()
  return useMemo(() => {
    const compare = new Intl.Collator(locale, { numeric: true }).compare
    return Object.keys(catalog).sort((a, b) => compare(catalog[a].name, catalog[b].name))
  }, [catalog, locale])
}

export function useDeckFilters<T extends Entry>(entries: T[], { library, copies, initialGroup, selected }: {
  library?: boolean; copies?: boolean; initialGroup?: DeckGroup; selected?: string
}) {
  const [org, , catalog] = useDeckOrganization()
  const language = useLanguage('')
  const { t, locale } = language
  const [state, set] = useState<Filters>(() => ({ ...defaultFilters, source: initialGroup ?? '' }))
  const filters = liveFilters(state, catalog)
  if (filters !== state) set(filters)
  const compare = useMemo(() => new Intl.Collator(locale, { numeric: true }).compare, [locale])
  const options = useMemo(() => ({
    groups: deckGroupOrder.filter(g => entries.some(entry => entry.group === g)),
    factions: [...new Set(entries.map(factionOf))].filter(Boolean),
    families: library ? [...new Set(entries.map(familyOf))] : [],
  }), [entries, library])
  const results = useMemo(() => {
    function title({ group, deck }: Entry) {
      if (filters.sort === 'identity') {
        const l = rebootFormat(deck.format) ? language.withRebootNames() : language
        return cards[deck.identity] ? l.title(cards[deck.identity]) : ''
      }
      return group === 'saved' ? deck.name : t(catalogKey(deck.name))
    }
    return filterDecks(entries, org, filters, selected, (a, b) => compare(title(a), title(b)))
  }, [entries, org, filters, selected, language, t, compare])
  // Keep active labels removable when only another seat uses them.
  const choices = useMemo(() => [...new Set([
    ...entries.flatMap(({ id }) => org[id]?.labels ?? []), ...filters.labels,
  ])].filter(id => catalog[id]).sort((a, b) => compare(catalog[a].name, catalog[b].name)),
  [entries, org, filters.labels, catalog, compare])
  const hint = !results.emptyScope ? '' : filters.scope === 'favorites' ? t('Star a deck to add it to Favorites.')
    : filters.scope === 'recent' ? t('Choose a deck for a match to see it here.') : ''
  const change = (update: Partial<Filters>) => set(prev => ({ ...prev, ...update }))
  const names = useCallback((id: string) => labelNames(catalog, org[id]?.labels), [catalog, org])
  return {
    ...filters, ...results, ...options, hint, choices, catalog, library, copies,
    labelNames: names,
    key: JSON.stringify(filters), change, clear: () => set(defaultFilters),
  }
}

type FilterView = ReturnType<typeof useDeckFilters>
export function LabelMark({ label: { name, color }, toggle }: { label: LabelCatalog[string]; toggle?: boolean }) {
  return <span className="orgMark" title={name}>
    <i aria-hidden="true" style={{ background: deckLabelPalette[color] }}>
      {toggle && <Glyph name="check" />}
    </i><bdi>{name}</bdi>
  </span>
}

export function DeckMarks({ id, active, expanded }: { id: string; active: string[]; expanded?: boolean }) {
  const [org, , catalog] = useDeckOrganization()
  const assigned = org[id]?.labels?.filter(id => catalog[id])
  if (!assigned?.length) return null
  const ids = [...assigned.filter(id => active.includes(id)), ...assigned.filter(id => !active.includes(id))]
  const visible = expanded ? ids : ids.slice(0, 2)
  const more = labelNames(catalog, ids.slice(visible.length))
  return <span className="orgMarks" data-expanded={expanded || undefined}>
    {visible.map(id => <LabelMark key={id} label={catalog[id]} />)}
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

function ToggleLabel({ id, filters: f }: { id: string; filters: FilterView }) {
  const active = f.labels.includes(id)
  return <button className="orgChip" aria-pressed={active}
    onClick={() => f.change({ labels: active ? f.labels.filter(k => k !== id) : [...f.labels, id] })}>
    <LabelMark label={f.catalog[id]} toggle />
  </button>
}

// Only the full workshop supplies the editor. The match picker and the
// room's "Edit a copy" share the filters without loading workshop actions.
export type LabelManagerProps = { ids: string[]; renamed: (to: string) => void }
type LabelTools = { filters: FilterView; manager?: ComponentType<LabelManagerProps> }

function LabelDialog({ filters: f, manager: Manager, close }: LabelTools & { close: () => void }) {
  const { t } = useLanguage()
  const [query, find] = useState('')
  const [managing, manage] = useState(false)
  const availableLabels = useLabelIds()
  const term = deckLabelKey(query)
  const choices = managing ? availableLabels : f.choices
  const ids = term ? choices.filter(id => deckLabelKey(f.catalog[id].name).includes(term)) : choices
  return <Modal menu label={t('Labels')} close={close}>
    <div className="orgSheet orgLabelSheet">
      <h2>{t('Labels')}</h2>
      {Manager && <ChoiceGroup role="group" className="orgScopes" value={managing} aria-label={t('Labels')}>
        <button aria-pressed={!managing} onClick={() => manage(false)}>{t('Filters')}</button>
        <button aria-pressed={managing} onClick={() => manage(true)}>{t('Manage labels')}</button>
      </ChoiceGroup>}
      <input type="search" placeholder={t('Search labels')} aria-label={t('Search labels')}
        value={query} onChange={e => find(e.target.value)}
        onKeyDown={e => { if (e.key === 'Escape' && query && !e.nativeEvent.isComposing) { e.preventDefault(); find('') } }} />
      <div className="orgLabelBody" key={String(managing)}
        style={Manager ? { height: Math.max(2, Math.min(availableLabels.length, 6)) * 50 + 4 } : undefined}>
        {!managing && <p>{t('Match all selected labels')}</p>}
        {managing && Manager ? <Manager ids={ids} renamed={name => {
          if (!deckLabelKey(name).includes(term)) find('')
        }} /> : <div className="orgLabelList">
          {ids.map(id => <ToggleLabel key={id} id={id} filters={f} />)}
        </div>}
        {!ids.length && <p role="status">{t(choices.length ? 'No matching labels' : 'No labels yet')}</p>}
      </div>
      <div className="orgActions">
        {!managing && <button onClick={() => f.change({ labels: [] })}>{t('Clear labels')}</button>}
        <button className="primary" onClick={e => dismissMenu(e.currentTarget, close)}>{t('Done')}</button>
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

export function DeckFilters({ filters: f, manager, children }: LabelTools & { children: ReactNode }) {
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
    <Glyph name="label" /><span>{t('Labels') + (f.labels.length ? ' · ' + f.labels.length : '')}</span>
  </button>
  // Promote additional selected labels but don't swap button positions on each tap.
  const quick = useMemo(() => {
    const ids = [...new Set([...f.labels.slice(0, 2), ...f.choices.slice(0, 2)])].slice(0, 2)
    return f.choices.filter(id => ids.includes(id))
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
        title={[...fields, ...labelNames(f.catalog, f.labels)].join(' · ') || t('Filters')}
        data-active={!!fields.length || undefined} onClick={() => show(true)}>
        <Glyph name="settings" /><span>{fields[0] || t('Filters')}</span>
        {fields.length > 1 && <bdi>{'+' + (fields.length - 1)}</bdi>}
        {!!f.labels.length && <b className="orgCompact">{'· ' + f.labels.length}</b>}
      </button>
    </div>
    {!!f.choices.length && <div className="orgLabels" role="group" aria-label={t('Match all selected labels')}>
      {quick.map(id => <ToggleLabel id={id} key={id} filters={f} />)}
      {labelButton}
      {!!f.labels.length && <button className="bare" title={t('Clear labels')} aria-label={t('Clear labels')}
        onClick={() => f.change({ labels: [] })}><Glyph name="close" /></button>}
    </div>}
    {advanced && <Modal menu label={t('Filters')} close={() => show(false)}>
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
          <button className="primary" onClick={e => dismissMenu(e.currentTarget, () => show(false))}>{t('Done')}</button>
        </div>
      </div>
    </Modal>}
    {labels && <LabelDialog filters={f} manager={manager} close={() => openLabels(false)} />}
  </div>
}

import { useMemo, useRef, useState, type ReactNode } from 'react'
import {
  cleanDeckLabel, deckLabelKey, labelColor, maxDeckLabelLength, maxDeckLabels, newLabelId, validDeckLabel,
} from '../../deckOrganization.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { DeckMarks, DeckStar, LabelMark, useLabelIds } from '../deckFilters.tsx'
import { labelNames } from '../deckFilterModel.ts'
import { visibleLimit } from '../disabled.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { dismissMenu, Modal } from '../shared.tsx'
import { useDeckOrganization } from '../useDeckOrganization.ts'
import { applyLabels, liveChanges, nextMembership, type LabelChange } from './labelChanges.ts'

function Membership({ count, total, pending, set, children }: {
  count: number; total: number; pending?: boolean
  set: (next?: boolean) => void; children: ReactNode
}) {
  const { t } = useLanguage()
  const initial = !count ? false : count === total ? true : undefined
  const state = pending ?? initial
  return <label>
    <input type="checkbox" ref={el => { if (el) el.indeterminate = state === undefined }}
      checked={!!state} onChange={() => set(nextMembership(initial, pending))} />
    {children}
    {state === undefined && <small>{t('Mixed')}</small>}
  </label>
}

type DraftSave = { copy: boolean; commit: () => string }

export function DraftLabels({ id, title, open }: { id?: string; title: string; open: () => void }) {
  const { t } = useLanguage()
  const [org, , catalog] = useDeckOrganization()
  const names = id ? labelNames(catalog, org[id]?.labels) : []
  const action = t('Edit labels')
  return <div className="ws-label-controls">
    <button className="bare ws-edit-labels" aria-haspopup="dialog" aria-label={action}
      aria-description={names.join(', ') || undefined} title={action} onClick={open}>
      <Glyph name="label" />
      {id && names.length ? <DeckMarks id={id} active={[]} /> : action}
    </button>
    {id && <DeckStar id={id} name={title} />}
  </div>
}

export function DeckLabels({ ids, draft, title, close, saved }: {
  ids: string[]; draft?: DraftSave; title: string; close: () => void; saved: () => void
}) {
  const { t } = useLanguage()
  const [org, , catalog, , update, deleted] = useDeckOrganization()
  const labels = useLabelIds()
  const [query, search] = useState('')
  const [favorite, star] = useState<boolean>()
  const [pending, stage] = useState(new Map<string, LabelChange>())
  const changes = liveChanges(catalog, pending, deleted)
  if (changes !== pending) stage(changes)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const name = cleanDeckLabel(query)
  const term = deckLabelKey(name)
  // Keep newly created labels visible at the top when search clears.
  const fresh = [...changes.keys()].reverse().filter(id => changes.get(id)?.create)
  const choices = [...fresh, ...labels].map(id => {
    const label = changes.get(id)?.create ?? catalog[id]
    return { id, label, key: deckLabelKey(label.name) }
  })
  const create = validDeckLabel(name) && !choices.some(({ key }) => key === term)
  function find(query: string) {
    search(query)
    if (list.current) list.current.scrollTop = 0
  }
  function change(id: string, checked?: boolean) {
    const next = new Map(changes)
    if (checked === undefined) next.delete(id)
    else next.set(id, { checked })
    stage(next)
  }
  function add() {
    const create = { name, color: labelColor(name) }
    stage(new Map(changes).set(newLabelId(name, catalog, deleted), { checked: true, create }))
    find('')
    input.current?.focus()
  }

  const counts = new Map<string, number>()
  for (const id of ids) for (const label of org[id]?.labels ?? [])
    counts.set(label, (counts.get(label) ?? 0) + 1)
  const total = draft ? 1 : ids.length
  const overLimit = useMemo(() => {
    if (draft) return changes.size > maxDeckLabels
    return changes.size > 0 && !applyLabels({ decks: org, labels: catalog, deleted }, ids, changes, favorite)
  }, [draft, changes, org, catalog, deleted, ids, favorite])
  function apply() {
    // A new deck or copy has no memberships until explicitly saved. Commit
    // first so the profile's queued preference edit sees the new saved ID.
    const targets = draft ? [draft.commit()] : ids
    update(prev => applyLabels(prev, targets, changes, favorite) ?? prev)
    saved()
  }
  const heading = t('Edit labels')
  return <Modal menu label={heading} close={close}>
    <section className="ws-label-edit">
      <header>
        <h2>{heading}</h2>
        <strong>{title}</strong>
        {ids.length > 1 && <p>{t('Mixed labels stay as they are unless you change them.')}</p>}
      </header>
      <input ref={input} type="search" aria-label={t('Find or create a label')}
        placeholder={t('Find or create a label')} maxLength={maxDeckLabelLength} value={query}
        onChange={e => find(e.target.value)} onKeyDown={e => {
          if (e.nativeEvent.isComposing) return
          if (e.key === 'Escape' && query) { e.preventDefault(); find('') }
          if (e.key === 'Enter' && create) { e.preventDefault(); add() }
        }} />
      <div ref={list} className="ws-label-list">
        {!term && <Membership count={ids.filter(id => org[id]?.favorite).length} total={total}
          pending={favorite} set={star}><Glyph name="star" />{t('Favorites')}</Membership>}
        {create && <button className="bare" onClick={add}>
          <Glyph name="plus" />{t('Create “{name}”', { name: opaque(name) })}
        </button>}
        {choices.filter(({ key }) => key.includes(term)).map(({ id, label }) =>
          <Membership key={id} count={counts.get(id) ?? 0} total={total}
            pending={changes.get(id)?.checked} set={checked => change(id, checked)}>
            <LabelMark label={label} />
          </Membership>)}
      </div>
      {overLimit ? <p role="alert">{t('Use up to {n} labels per deck.', { n: maxDeckLabels })}</p> :
        name && !validDeckLabel(name) && <p role="alert">{t('Invalid label')}</p>}
      <div className="ws-label-buttons">
        <button onClick={e => dismissMenu(e.currentTarget, close)}>{t('Cancel')}</button>
        <button className="primary" disabled={visibleLimit(overLimit || !changes.size && favorite === undefined, 'input')}
          onClick={e => dismissMenu(e.currentTarget, apply)}>{t(!draft ? 'Save labels' : draft.copy ? 'Save copy & labels' : 'Save deck & labels')}</button>
      </div>
    </section>
  </Modal>
}

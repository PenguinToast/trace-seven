import { useRef, useState, type ReactNode } from 'react'
import {
  cleanDeckLabel, deckLabelKey, maxDeckLabelLength, maxDeckLabels, validDeckLabel,
} from '../../deckOrganization.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { DeckMarks, DeckStar, LabelMark, useLabelNames } from '../deckFilters.tsx'
import { visibleLimit } from '../disabled.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { dismissMenu, Modal } from '../shared.tsx'
import { useDeckOrganization } from '../useDeckOrganization.ts'
import { applyLabels, nextMembership, type LabelChange } from './labelChanges.ts'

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
  const [org] = useDeckOrganization()
  const labels = id && org[id]?.labels
  const action = t('Edit labels')
  return <div className="ws-label-controls">
    <button className="bare ws-edit-labels" aria-haspopup="dialog" aria-label={action}
      aria-description={labels ? labels.join(', ') : undefined} title={action} onClick={open}>
      <Glyph name="label" />
      {id && labels?.length ? <DeckMarks id={id} active={[]} /> : action}
    </button>
    {id && <DeckStar id={id} name={title} />}
  </div>
}

export function DeckLabels({ ids, draft, title, close, saved }: {
  ids: string[]; draft?: DraftSave; title: string; close: () => void; saved: () => void
}) {
  const { t } = useLanguage()
  const [org, update] = useDeckOrganization()
  const labels = useLabelNames()
  const [query, search] = useState('')
  const [favorite, star] = useState<boolean>()
  const [changes, stage] = useState(new Map<string, LabelChange>())
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const name = cleanDeckLabel(query)
  const term = deckLabelKey(name)
  const choices = new Map(labels.map(s => [deckLabelKey(s), s]))
  // Keep newly created labels visible at the top when search clears.
  const fresh = [...changes].reverse().filter(([key]) => !choices.has(key))
    .map(([key, edit]) => [key, edit.name] as const)
  const create = !!name && !choices.has(term) && !changes.has(term) && validDeckLabel(name)
  function find(query: string) {
    search(query)
    if (list.current) list.current.scrollTop = 0
  }
  function change(name: string, checked?: boolean) {
    const key = deckLabelKey(name)
    const next = new Map(changes)
    if (checked === undefined) next.delete(key)
    else next.set(key, { name, checked })
    stage(next)
  }
  function add() {
    change(name, true)
    find('')
    input.current?.focus()
  }

  const counts = new Map<string, number>()
  for (const id of ids) for (const label of org[id]?.labels ?? []) {
    const key = deckLabelKey(label)
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  const total = draft ? 1 : ids.length
  const overLimit = draft ? changes.size > maxDeckLabels
    : changes.size > 0 && !applyLabels(org, ids, changes, favorite)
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
        {[...fresh, ...choices].filter(([key]) => key.includes(term)).map(([key, name]) =>
          <Membership key={key} count={counts.get(key) ?? 0} total={total}
            pending={changes.get(key)?.checked} set={checked => change(name, checked)}>
            <LabelMark name={name} />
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

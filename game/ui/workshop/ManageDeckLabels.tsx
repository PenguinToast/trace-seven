import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import {
  cleanDeckLabel, deckLabelKey, deckLabelPalette, labelColor, maxDeckLabelLength,
  validDeckLabel, type DeckLabelColor,
} from '../../deckOrganization.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { LabelMark, type LabelManagerProps } from '../deckFilters.tsx'
import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { dismissMenu, Modal } from '../shared.tsx'
import { useDeckOrganization, useLabelSettings } from '../useDeckOrganization.ts'

const colorNames = {
  mint: 'Mint', orange: 'Orange', purple: 'Purple', yellow: 'Yellow', blue: 'Blue', pink: 'Pink',
} as const satisfies Record<DeckLabelColor, string>

export function ManageDeckLabels({ names, changed }: LabelManagerProps) {
  const { t, quantity } = useLanguage()
  const [org] = useDeckOrganization()
  const [, edit] = useLabelSettings()
  const [current, open] = useState('')
  const list = useRef<HTMLDivElement>(null)
  const nextFocus = useRef<string | null>(null)
  const counts = useMemo(() => {
    const totals = new Map<string, number>()
    for (const entry of Object.values(org)) for (const label of entry.labels ?? []) {
      const key = deckLabelKey(label)
      totals.set(key, (totals.get(key) ?? 0) + 1)
    }
    return totals
  }, [org])
  function save(to: string | null, color: DeckLabelColor) {
    const index = names.indexOf(current)
    nextFocus.current = to ?? names[index + 1] ?? names[index - 1] ?? ''
    edit(current, to, color)
    changed(current, to)
    open('')
  }
  // The original button may have been removed or moved in the sorted list.
  useLayoutEffect(() => {
    if (nextFocus.current === null) return
    const row = list.current?.children[names.indexOf(nextFocus.current)]
    if (row instanceof HTMLButtonElement) row.focus()
    else list.current?.closest('.orgSheet')?.querySelector<HTMLButtonElement>('.orgActions button')?.focus()
    nextFocus.current = null
  }, [current, names])
  return <>
    <div className="orgLabelList orgManageList" ref={list}>
      {names.map(name => <button className="orgManageRow" key={name} aria-haspopup="dialog"
        aria-label={t('Edit label') + ' · ' + name}
        aria-description={quantity(counts.get(deckLabelKey(name))!, 'deck')}
        onClick={() => open(name)}>
        <LabelMark name={name} />
        <span>{quantity(counts.get(deckLabelKey(name))!, 'deck')}</span>
        <Glyph name="edit" />
      </button>)}
    </div>
    {current && counts.has(deckLabelKey(current)) &&
      <EditLabel name={current} counts={counts} save={save} close={() => open('')} />}
  </>
}

function EditLabel({ name, counts, save, close }: {
  name: string; counts: Map<string, number>; save: (name: string | null, color: DeckLabelColor) => void; close: () => void
}) {
  const { t, quantity } = useLanguage()
  const [colors] = useLabelSettings()
  const initial = labelColor(name, colors)
  const [raw, rename] = useState(name)
  const [choice, pick] = useState<DeckLabelColor>()
  const [deleting, confirm] = useState(false)
  const color = choice ?? initial
  const next = cleanDeckLabel(raw)
  const key = deckLabelKey(name)
  const usage = quantity(counts.get(key)!, 'deck')
  const duplicate = deckLabelKey(next) !== key && counts.has(deckLabelKey(next))
  const nameProblem = !validDeckLabel(next) ? t('Invalid label') : duplicate ? t('This label already exists.') : ''
  const ready = !nameProblem && (next !== name || color !== initial)
  const id = useId()
  return <Modal label={t('Edit label')} close={close}>
    <form className="orgSheet orgLabelForm" onSubmit={e => {
      e.preventDefault()
      if (ready) dismissMenu(e.currentTarget, () => save(next, color))
    }}>
      <h2>{t('Edit label')} <span>{usage}</span></h2>
      <p>{t('Changes apply to all decks with this label, including archived decks.')}</p>
      <label className="orgName">{t('Label name')}
        <input value={raw} maxLength={maxDeckLabelLength} aria-invalid={!!nameProblem}
          aria-describedby={nameProblem ? id : undefined} onChange={e => rename(e.target.value)} />
      </label>
      <div role="radiogroup" aria-label={t('Color')} className="orgPalette">
        <span>{t('Color')} · {t(colorNames[color])}</span>
        {(Object.keys(deckLabelPalette) as DeckLabelColor[]).map(value =>
          <label key={value} title={t(colorNames[value])} style={{ color: deckLabelPalette[value] }}>
            <input type="radio" name={id} value={value} checked={value === color}
              onChange={() => pick(value)} aria-label={t(colorNames[value])} />
            <span><Glyph name="check" /></span>
          </label>)}
      </div>
      {nameProblem && <p role="alert" id={id}>{nameProblem}</p>}
      <div className="orgActions">
        <button type="button" className="bare" aria-haspopup="dialog" onClick={() => confirm(true)}>
          <Glyph name="delete" />{t('Delete label')}
        </button>
        <button type="submit" className="primary" disabled={visibleLimit(!ready, 'input')}>{t('Save changes')}</button>
      </div>
    </form>
    {deleting && <Modal label={t('Delete label')} close={() => confirm(false)}>
      <div className="orgSheet orgDeleteLabel">
        <h2>{t('Delete “{name}” from all decks?', { name: opaque(name) })}</h2>
        <div><LabelMark name={name} /> <span>· {usage}</span></div>
        <p>{t('Your decks will stay in the library.')}</p>
        <div className="orgActions">
          <button onClick={e => dismissMenu(e.currentTarget, () => confirm(false))}>{t('Cancel')}</button>
          <button className="ws-delete" onClick={e => dismissMenu(e.currentTarget, () => save(null, color))}>
            <Glyph name="delete" />{t('Delete label')}
          </button>
        </div>
      </div>
    </Modal>}
  </Modal>
}

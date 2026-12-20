import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import {
  cleanDeckLabel, deckLabelKey, deckLabelPalette, maxDeckLabelLength,
  validDeckLabel, type DeckLabelColor,
} from '../../deckOrganization.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { LabelMark, type LabelManagerProps } from '../deckFilters.tsx'
import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { dismissMenu, Modal } from '../shared.tsx'
import { useDeckOrganization } from '../useDeckOrganization.ts'

const colorNames = {
  mint: 'Mint', orange: 'Orange', purple: 'Purple', yellow: 'Yellow', blue: 'Blue', pink: 'Pink',
} as const satisfies Record<DeckLabelColor, string>

export function ManageDeckLabels({ ids, renamed }: LabelManagerProps) {
  const { t, quantity } = useLanguage()
  const [org, , catalog, edit] = useDeckOrganization()
  const [current, open] = useState('')
  const list = useRef<HTMLDivElement>(null)
  const nextFocus = useRef<string | null>(null)
  const counts = useMemo(() => {
    const totals = new Map<string, number>()
    for (const entry of Object.values(org)) for (const id of entry.labels ?? [])
      totals.set(id, (totals.get(id) ?? 0) + 1)
    return totals
  }, [org])
  function save(to: string | null | undefined, color?: DeckLabelColor) {
    const index = ids.indexOf(current)
    nextFocus.current = to === null ? ids[index + 1] ?? ids[index - 1] ?? '' : current
    edit(current, to, color)
    if (to) renamed(to)
    open('')
  }
  // The original button may have been removed or moved in the sorted list.
  useLayoutEffect(() => {
    if (current && !catalog[current]) {
      nextFocus.current = ids[0] ?? ''
      open('')
    }
    if (nextFocus.current === null) return
    const row = list.current?.children[ids.indexOf(nextFocus.current)]
    if (row instanceof HTMLButtonElement) row.focus()
    else list.current?.closest('.orgSheet')?.querySelector<HTMLButtonElement>('.orgActions button')?.focus()
    nextFocus.current = null
  }, [current, catalog, ids])
  return <>
    <div className="orgLabelList orgManageList" ref={list}>
      {ids.map(id => <button className="orgManageRow" key={id} aria-haspopup="dialog"
        aria-label={t('Edit label') + ' · ' + catalog[id].name}
        aria-description={quantity(counts.get(id) ?? 0, 'deck')}
        onClick={() => open(id)}>
        <LabelMark label={catalog[id]} />
        <span>{quantity(counts.get(id) ?? 0, 'deck')}</span>
        <Glyph name="edit" />
      </button>)}
    </div>
    {current && catalog[current] &&
      <EditLabel key={current} labelId={current} count={counts.get(current) ?? 0} save={save} close={() => open('')} />}
  </>
}

function EditLabel({ labelId, count, save, close }: {
  labelId: string; count: number; save: (name: string | null | undefined, color?: DeckLabelColor) => void; close: () => void
}) {
  const { t, quantity } = useLanguage()
  const [, , catalog] = useDeckOrganization()
  const { name, color: initial } = catalog[labelId]
  // Untouched fields follow remote changes, including while the form is open.
  const [typed, rename] = useState<string>()
  const raw = typed ?? name
  const [choice, pick] = useState<DeckLabelColor>()
  const [deleting, confirm] = useState(false)
  const color = choice ?? initial
  const next = cleanDeckLabel(raw)
  const key = deckLabelKey(next)
  const usage = quantity(count, 'deck')
  const duplicate = next !== name && Object.keys(catalog).some(id => id !== labelId && deckLabelKey(catalog[id].name) === key)
  const nameProblem = !validDeckLabel(next) ? t('Invalid label') : duplicate ? t('This label already exists.') : ''
  const ready = !nameProblem && (next !== name || color !== initial)
  const id = useId()
  return <Modal label={t('Edit label')} close={close}>
    <form className="orgSheet orgLabelForm" onSubmit={e => {
      e.preventDefault()
      if (ready) dismissMenu(e.currentTarget, () => save(next === name ? undefined : next, color === initial ? undefined : color))
    }}>
      <h2>{t('Edit label')} <span>{usage}</span></h2>
      <p>{t('Changes apply to all decks with this label, including archived decks.')}</p>
      <label className="orgName">{t('Label name')}
        <input value={raw} maxLength={maxDeckLabelLength} aria-invalid={!!nameProblem}
          aria-describedby={nameProblem ? id : undefined} onChange={e => rename(e.target.value === name ? undefined : e.target.value)} />
      </label>
      <div role="radiogroup" aria-label={t('Color')} className="orgPalette">
        <span>{t('Color')} · {t(colorNames[color])}</span>
        {(Object.keys(deckLabelPalette) as DeckLabelColor[]).map(value =>
          <label key={value} title={t(colorNames[value])} style={{ color: deckLabelPalette[value] }}>
            <input type="radio" name={id} value={value} checked={value === color}
              onChange={() => pick(value === initial ? undefined : value)} aria-label={t(colorNames[value])} />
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
        <div><LabelMark label={catalog[labelId]} /> <span>· {usage}</span></div>
        <p>{t('Your decks will stay in the library.')}</p>
        <div className="orgActions">
          <button onClick={e => dismissMenu(e.currentTarget, () => confirm(false))}>{t('Cancel')}</button>
          <button className="ws-delete" onClick={e => dismissMenu(e.currentTarget, () => save(null))}>
            <Glyph name="delete" />{t('Delete label')}
          </button>
        </div>
      </div>
    </Modal>}
  </Modal>
}

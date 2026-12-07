import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from './artwork.ts'
import { useLayoutEffect, useRef } from 'react'
import { Glyph } from '../icons.tsx'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import type { PickDraft } from './pickDraft.ts'
import { pickedCards } from '../table/choiceLabels.ts'
import { visibleBox } from '../table/motionElements.ts'
import { useFaceArt } from '../table/presentation.ts'
import { travelPick } from './pickMotion.ts'

export function PickSteps({ steps }: { steps: NonNullable<View['pickSteps']> }) {
  const { t, card, translate } = useLanguage()
  const cardArt = useCardArt()
  const current = steps.findIndex(s => !s.id)
  return <div className="pickSteps" role="status" aria-label={t('Card destinations')}>
    {steps.map(({ id, zone, zoneMessage, task, taskMessage }, i) => {
      const c = id && cards[id]
      return <div key={i} data-zone={zone} aria-current={i === current ? 'step' : undefined}
        data-preview={c ? cardArt(c.art) : undefined}>
        {c && <img data-step={i} src={cardArt(c.art)} alt="" />}
        <span>{zoneMessage ? translate(zoneMessage) : zone}<small>{c ? card(c).title : taskMessage ? translate(taskMessage) : task}</small></span>
      </div>
    })}
  </div>
}

export function PickProgress({ view, draft, disabled }: { view: View; draft?: PickDraft; disabled?: boolean }) {
  const language = useLanguage()
  const { t, translate } = language
  const faceArt = useFaceArt()
  const progress = view.pickProgress
  const tray = useRef<HTMLDivElement>(null)
  const previous = useRef(draft?.keys)
  const keys = draft?.keys
  useLayoutEffect(() => {
    const before = previous.current
    previous.current = keys
    if (!draft || draft.ordering || !tray.current || !before || draft.keys.length !== before.length + 1) return
    const { a } = draft.selected.at(-1)!
    const el = tray.current, slot = el.querySelector<HTMLImageElement>('[data-pick-key="' + CSS.escape(a.key) + '"] img')
    const sheet = el.closest('.pickSheet')
    if (!slot || !sheet && document.querySelector('dialog[open]')) return
    el.scrollLeft = el.scrollWidth
    const origin = sheet
      ? sheet.querySelector('.pickCard[data-action="' + CSS.escape(a.key) + '"] img')
      : a.card && el.closest('.table')?.querySelector('.face[data-uid="' + CSS.escape(a.card) + '"] .cardart')
    return travelPick(origin ? visibleBox(origin) : undefined, slot)
  }, [keys])
  if (!progress) return null
  const picks = pickedCards(view, language)
  if (draft) picks.push(...draft.selected.map(({ a }) => ({ id: a.id, name: language.label(a) })))
  const ordered = !!progress.orderedPrints
  const editable = draft && !ordered
  return <div className="pickProgress" role="status">
    <small>{ordered ? t('Order from top') : draft?.group.commitMessage ? translate(draft.group.commitMessage) : t('Chosen')} · {picks.length} / {progress.limit}</small>
    {(picks.length > 0 || editable) && <div className="pickSlots" ref={tray}>
      {picks.map(({ id, name }, i) => {
        const item = draft?.selected[i - draft.fixed]
        const art = item ? faceArt(item.face) : id && faceArt({ uid: '', id })
        const content = <>{art && <img src={art} alt="" />}<span>{ordered && <b>{i + 1}</b>}{name}</span></>
        return editable && item
          ? <button key={item.a.key} data-pick-key={item.a.key} data-preview={art} disabled={disabled}
              aria-label={t('Deselect') + ' ' + name} onClick={() => draft.toggle(item.a)}>
              {content}<Glyph name="minus" />
            </button>
          : <div key={i} data-preview={art}>{content}</div>
      })}
      {editable && Array.from({ length: Math.min(3, progress.limit) - picks.length }, (_, i) =>
        <div key={'empty' + i} aria-hidden="true" className="emptyPick">{picks.length + i + 1}</div>)}
    </div>}
  </div>
}

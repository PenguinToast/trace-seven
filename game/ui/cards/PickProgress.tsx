import { cardLabel } from './names.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from './artwork.ts'
import { useId, useLayoutEffect, useRef } from 'react'
import { Glyph } from '../icons.tsx'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import type { PickDraft } from './pickDraft.ts'
import { pickedCards, rigCopies } from '../table/choiceLabels.ts'
import { CopyBadge } from './CopyBadge.tsx'
import { visibleBox } from '../table/motionElements.ts'
import { useFaceArt } from '../table/presentation.ts'
import { travelPick } from './pickMotion.ts'
import './pickReview.css'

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
        <span>{zoneMessage ? translate(zoneMessage) : zone}<small>{c ? cardLabel(card(c).title) : taskMessage ? translate(taskMessage) : task}</small></span>
      </div>
    })}
  </div>
}

function usePicks(view: View, draft?: PickDraft) {
  const language = useLanguage()
  const faceArt = useFaceArt()
  const fixed = pickedCards(view, language).map(({ id, name }) => ({
    name, item: undefined, art: id && faceArt({ uid: '', id }),
  }))
  const selected = draft?.selected.map(item => ({ name: language.label(item.a), item, art: faceArt(item.face) })) ?? []
  return [...fixed, ...selected]
}

export function PickProgress({ view, draft, disabled }: { view: View; draft?: PickDraft; disabled?: NativeDisabled }) {
  const { t, translate } = useLanguage()
  const picks = usePicks(view, draft)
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
    if (!slot || document.querySelector('dialog[open]')) return
    el.scrollLeft = el.scrollWidth
    const origin = a.card && el.closest('.table')?.querySelector('.face[data-uid="' + CSS.escape(a.card) + '"] .cardart')
    return travelPick(origin ? visibleBox(origin) : undefined, slot)
  }, [keys])
  if (!progress) return null
  const ordered = !!progress.orderedPrints
  const editable = draft && !ordered
  return <div className="pickProgress" role="status">
    <small>{ordered ? t('Order from top') : draft?.group.commitMessage ? translate(draft.group.commitMessage) : t('Chosen')} · {picks.length} / {progress.limit}</small>
    {(picks.length > 0 || editable) && <div className="pickSlots" ref={tray}>
      {picks.map(({ item, art, name }, i) => {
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

// Keep the footer accessible. On short screens the list is beside it.
// Both rectangles already respect the dialog's safe areas and fold pane.
function placeReview(panel: HTMLElement) {
  const footer = panel.parentElement!.getBoundingClientRect()
  const dialog = panel.closest('dialog')!
  const list = dialog.querySelector('.pickList')!.getBoundingClientRect()
  const beside = list.right <= footer.left
  const box = beside ? list : footer
  const width = Math.min(330, box.width)
  const bottom = beside ? list.bottom : footer.top - 6
  Object.assign(panel.style, {
    left: box.left + (box.width - width) / 2 + 'px',
    bottom: innerHeight - bottom + 'px',
    width: width + 'px',
    maxHeight: bottom - (beside ? list.top : dialog.getBoundingClientRect().top + 4) + 'px',
  })
}

function watchReview(panel: HTMLElement, trigger: HTMLButtonElement, signal: AbortSignal) {
  const dialog = panel.closest('dialog')!
  const place = () => placeReview(panel)
  place()
  window.addEventListener('resize', place, { signal })
  dialog.addEventListener('focusin', e => {
    if (e.target !== trigger && !panel.contains(e.target as Node)) panel.hidePopover()
  }, { signal })
  dialog.addEventListener('keydown', e => {
    if (e.isComposing || e.metaKey || e.altKey || e.ctrlKey) return
    const key = e.key
    if (key === 'Escape') {
      // WebKit can otherwise close the chooser on the same Escape.
      e.preventDefault()
      e.stopPropagation()
      panel.hidePopover()
      trigger.focus()
      return
    }
    if (key === 'Enter' && e.repeat) e.preventDefault()
    const items = [...panel.querySelectorAll<HTMLButtonElement>('button:enabled')]
    const i = items.findIndex(b => b === e.target)
    if (i < 0 && e.target !== trigger) return
    const next = key === 'Home' ? items[0] : key === 'End' ? items.at(-1)
      : key === 'ArrowDown' ? items[i + 1] : key === 'ArrowUp' ? items[i - 1] : undefined
    if (next) {
      e.preventDefault()
      next.focus()
    }
  }, { signal })
}

export function PickReview({ view, draft, copies, payment, disabled }: {
  view: View; draft: PickDraft; copies?: Map<string, number>; payment?: boolean; disabled?: NativeDisabled
}) {
  const { t } = useLanguage()
  const id = useId()
  const picks = usePicks(view, draft)
  const numbers = copies ?? rigCopies(view.rig)
  const count = picks.length + ' / ' + (draft.fixed + draft.limit)
  const label = payment ? t('Payment order') : t('Chosen') + ' · ' + count
  const panel = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const removed = useRef<{ index: number; key: string } | undefined>(undefined)
  const tracking = useRef<AbortController | undefined>(undefined)
  useLayoutEffect(() => () => tracking.current?.abort(), [])
  useLayoutEffect(() => {
    const el = panel.current!
    const item = removed.current
    removed.current = undefined
    if (!el.matches(':popover-open')) return
    placeReview(el)
    if (!item) return
    const buttons = el.querySelectorAll('button')
    if (buttons.length) buttons[Math.min(item.index, buttons.length - 1)].focus()
    else {
      el.hidePopover()
      // A filter can hide the tile just removed from the review.
      const sheet = el.closest('.pickSheet')!
      const target = sheet.querySelector<HTMLElement>('.pickCard[data-action="' + CSS.escape(item.key) + '"]')
        ?? sheet.querySelector<HTMLElement>('input[type=search], .pickCard:enabled')
      target?.focus()
    }
  }, [draft.keys])
  return <>
    <button className="reviewPicks" ref={trigger} tabIndex={0} popoverTarget={id} disabled={visibleLimit(!picks.length, 'selection')}
      title={t('Review selection')} aria-label={t('Review selection') + ' · ' + count}>
      <span aria-live="polite" aria-atomic="true"><span key={count}>{count}</span></span>
    </button>
    <div className="pickReview" id={id} ref={panel} popover="auto" role="group" aria-label={label}
      onBeforeToggle={e => {
        tracking.current?.abort()
        if (e.newState !== 'open') return
        tracking.current = new AbortController()
        watchReview(e.currentTarget, trigger.current!, tracking.current.signal)
      }}>
      <strong>{label}</strong>
      {picks.map(({ item, art, name }, i) => {
        const copy = item && numbers.get(item.face.uid)
        const suffix = copy ? ' #' + copy : ''
        const place = payment ? i + 1 : '✓'
        const row = <>{art && <span className="pickReviewArt">
          <img src={art} alt="" /><CopyBadge copy={copy} />
        </span>}<span>{name}{!art && suffix}</span></>
        return item ? <button key={item.a.key} tabIndex={0} data-pick-key={item.a.key} data-place={place} disabled={disabled}
          aria-label={(payment ? place + ' · ' : '') + t('Deselect') + ' ' + name + suffix}
          onClick={() => {
            removed.current = { index: i - draft.fixed, key: item.a.key }
            draft.toggle(item.a)
          }}>
          {row}<Glyph name="minus" />
        </button> : <div key={i} data-place={place}>{row}<Glyph name="lock" /></div>
      })}
    </div>
  </>
}

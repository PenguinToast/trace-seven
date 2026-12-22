import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { display } from '../i18n/slots.ts'
import { pickMotion } from './pickMotion.ts'
import { dragHint, useOrderDrag } from './useOrderDrag.ts'
import './archivesDrag.css'

const localY = (list: HTMLElement, y: number) => y - list.getBoundingClientRect().top + list.scrollTop

// Hit-test untransformed rows, even while two differently sized entries
// are sliding past one another. Collapsed copies move together.
function rowAt(list: HTMLOListElement, _x: number, y: number) {
  const rows = list.children, at = localY(list, y)
  let lo = 0, hi = rows.length - 1
  while (lo < hi) {
    const i = (lo + hi) >>> 1
    if (at < (rows[i + 1] as HTMLElement).offsetTop) hi = i
    else lo = i + 1
  }
  return lo
}

// Translate the original row once per pointer frame. Only a new landing
// position changes React state. Clamp at the ends to keep the dragged
// element from growing the scroll area during edge scrolling.
function lift(list: HTMLOListElement, from: number, y: number, snapshot: Map<HTMLElement, number>) {
  const rows = Array.from(list.children) as HTMLElement[]
  const source = rows[from], start = localY(list, y)
  const height = source.getBoundingClientRect().height
  const min = -source.offsetTop, max = min + list.scrollHeight - height
  let slot: number | undefined
  return {
    track(y: number, to: number) {
      const dy = Math.min(max, Math.max(min, localY(list, y) - start))
      if (slot !== to) {
        const target = rows[to] ?? source
        const top = target.offsetTop + (to > from ? target.offsetHeight - height : 0)
        if (slot === undefined) {
          source.dataset.lifted = ''
          list.style.setProperty('--archives-size', height + 'px')
        }
        source.toggleAttribute('data-outside', to < 0)
        list.style.setProperty('--archives-slot', top + 'px')
        slot = to
      }
      source.style.translate = '0 ' + dy + 'px'
    },
    finish(settle: boolean) {
      if (slot === undefined) return
      if (settle && pickMotion(list)) {
        const origin = localY(list, 0)
        for (const row of rows) snapshot.set(row, row.getBoundingClientRect().top + origin)
      }
      source.style.removeProperty('translate')
      delete source.dataset.lifted
      delete source.dataset.outside
      list.style.removeProperty('--archives-size')
      list.style.removeProperty('--archives-slot')
    },
  }
}

export function useArchivesDrag(
  keys: string[], reorder: (from: number, to: number) => void, disabled: NativeDisabled, quote?: string,
) {
  const { t } = useLanguage()
  const [armed, arm] = useState<string>()
  const moved = useRef<string>(undefined)
  const locked = disabled || visibleLimit(keys.length < 2, 'count')
  const snapshot = useRef(new Map<HTMLElement, number>())
  const scope = useMemo(() => JSON.stringify([quote, keys]), [quote, keys])
  const { list, grab, drag, guards } = useOrderDrag(rowAt, move, locked, tap, {
    scope, start: (el, from, y) => lift(el, from, y, snapshot.current),
  })
  const hint = t('Drag or tap numbers to reorder.') + ' ' + t(dragHint)
  const indices = useMemo(() => new Map(keys.map((key, i) => [key, i])), [keys])

  function move(from: number, to: number) {
    arm(undefined)
    if (locked || from === to || !keys[from] || !keys[to]) return
    moved.current = keys[from]
    reorder(from, to)
  }
  function tap(i: number) {
    if (locked) return
    if (armed === undefined) arm(keys[i])
    else move(keys.indexOf(armed), i)
  }
  useLayoutEffect(() => { arm(undefined) }, [locked, scope])
  useLayoutEffect(() => {
    const key = moved.current
    if (!key) return
    moved.current = undefined
    const handle = list.current?.querySelector<HTMLButtonElement>('[data-archive-order="' + CSS.escape(key) + '"]')
    if (!handle) return
    handle.focus({ preventScroll: true })
    handle.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    if (!snapshot.current.size && pickMotion(handle)) {
      const pulse = handle.animate([{ opacity: .5 }, {}], { duration: 170, id: 'boardFeedback' })
      return () => pulse.cancel()
    }
  }, [scope, list, locked])
  // Continue any partial slides into the committed order (or back on
  // cancel). Never fly a canceled row back through an entire long list.
  useLayoutEffect(() => {
    if (drag || !snapshot.current.size) return
    const slides: Animation[] = []
    const rows = Array.from(snapshot.current, ([row, y]) => ({ row, dy: y - row.offsetTop, height: row.offsetHeight }))
    snapshot.current.clear()
    for (const { row, dy, height } of rows) {
      if (Math.abs(dy) < 1 || Math.abs(dy) > height * 2) continue
      const slide = row.animate([{ translate: '0 ' + dy + 'px' }, {}], { duration: 170, easing: 'cubic-bezier(.2,.7,.25,1)' })
      slide.id = 'boardFeedback'
      slides.push(slide)
    }
    return () => { for (const slide of slides) slide.cancel() }
  }, [drag, scope, locked])

  function row(key: string) {
    const i = indices.get(key)!
    return {
      'data-drag': i === drag?.from || undefined,
      'data-drop': i !== drag?.to || i === drag.from ? undefined : i < drag.from ? 'before' : 'after',
      'data-slide': !drag || drag.to < 0 ? undefined
        : drag.from < i && i <= drag.to ? 'up' : drag.to <= i && i < drag.from ? 'down' : undefined,
    }
  }
  function handle(key: string, spoken: string) {
    const i = indices.get(key)!
    const selected = armed === key
    return {
      type: 'button' as const, className: 'archivesHandle', 'data-archive-order': key, disabled: locked,
      title: hint, 'aria-keyshortcuts': 'ArrowUp ArrowDown Home End', 'aria-pressed': selected,
      'aria-label': armed && !selected ? t('Move to {0}', { 0: display(spoken) }) : t('Move') + ' · ' + spoken,
      'aria-description': selected ? t('Choose a position for {0}.', { 0: display(spoken) }) : hint,
      onPointerDown: (e: PointerEvent) => grab(e, i),
      onClick: () => tap(i),
      onKeyDown(e: KeyboardEvent) {
        const to = { ArrowUp: i - 1, ArrowDown: i + 1, Home: 0, End: keys.length - 1 }[e.key]
        if (to === undefined) return
        e.stopPropagation()
        e.preventDefault()
        move(i, to)
      },
    }
  }
  // Guard the footer as well as the rows. Releasing a touch over Access all
  // cancels the drag and cannot send a command on the synthetic click.
  return { list, row, handle, guards: {
    onPointerDownCapture() {
      if (!drag) guards.onPointerDownCapture()
    },
    onClickCapture(e: MouseEvent) {
      guards.onClickCapture(e)
      // Keep a two-tap move armed while scrolling to a distant row.
      if (armed && !e.defaultPrevented && !(e.target as Element).closest('.archivesHandle')) arm(undefined)
    },
    onKeyDown(e: KeyboardEvent) {
      if (e.key !== 'Escape' || armed === undefined) return
      e.stopPropagation()
      e.preventDefault()
      arm(undefined)
    },
  } }
}

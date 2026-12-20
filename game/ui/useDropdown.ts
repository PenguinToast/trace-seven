import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { paneBounds } from './paneBounds.ts'

// Keep the menu in its dialog's focus scope, but use the native top layer
// so scrolling panels can't clip it. Only measure while the menu is open.
function place(menu: HTMLElement, anchor: HTMLElement) {
  const rect = anchor.getBoundingClientRect()
  const { left, right, top, bottom } = paneBounds(rect)
  if (rect.bottom < top || rect.top > bottom || !rect.width) {
    menu.hidePopover()
    return
  }
  menu.style.setProperty('--anchor-width', rect.width + 'px')
  menu.style.maxWidth = right - left + 'px'
  menu.style.maxHeight = bottom - top + 'px'
  const { width, height } = menu.getBoundingClientRect()
  const above = rect.top - top, below = bottom - rect.bottom
  // Prefer below, then above. On short phones let the list overlap
  // the field if necessary, keeping the last option in reach.
  const y = below < height + 3 && above > below ? rect.top - height - 3 : rect.bottom + 3
  menu.style.left = Math.max(left, Math.min(right - width, rect.left)) + 'px'
  menu.style.top = Math.max(top, Math.min(bottom - height, y)) + 'px'
}

export function useDropdown() {
  const id = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const [start, show] = useState<'selected' | 'first' | 'last'>()
  const items = () => [...menu.current!.querySelectorAll<HTMLButtonElement>('button[role^=menuitem]')]
  function close() {
    menu.current?.hidePopover()
    show(undefined)
    trigger.current?.focus({ preventScroll: true })
  }
  useLayoutEffect(() => {
    if (!start) return
    const button = trigger.current!, list = menu.current!
    const anchor = button.parentElement!
    button.focus({ preventScroll: true })
    list.showPopover()
    const position = () => place(list, anchor)
    position()
    const rows = items()
    const active = start === 'last' ? rows.at(-1) : start === 'selected'
      ? rows.find(item => item.matches('[aria-checked=true], [aria-current=true]')) : undefined
    ;(active ?? rows[0]).focus({ preventScroll: true })
    if (active) list.scrollTop = Math.max(0, active.offsetTop + active.offsetHeight - list.clientHeight)

    const events = new AbortController()
    const { signal } = events
    window.addEventListener('resize', position, { signal })
    window.visualViewport?.addEventListener('resize', position, { signal })
    window.visualViewport?.addEventListener('scroll', position, { signal })
    window.addEventListener('scroll', e => {
      if (e.target instanceof Node && e.target.contains(button)) position()
    }, { signal, capture: true })
    return () => events.abort()
  }, [start])
  function navigate(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key === 'Tab') return close() // Continue native tab order from the trigger.
    if (!['Escape', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)) return
    e.preventDefault()
    e.stopPropagation() // Escape must leave a parent dialog open.
    if (e.key === 'Escape') return close()
    const rows = items(), i = rows.indexOf(document.activeElement as HTMLButtonElement)
    const next = e.key === 'Home' ? 0 : e.key === 'End' ? rows.length - 1
      : (i + rows.length + (e.key === 'ArrowDown' ? 1 : -1)) % rows.length
    rows[next].focus()
  }
  return {
    open: !!start, close,
    trigger: {
      ref: trigger, popoverTarget: id, 'aria-haspopup': 'menu' as const, 'aria-expanded': !!start,
      onClick(e: MouseEvent) {
        e.preventDefault()
        if (start) close()
        else show('selected')
      },
      onKeyDown(e: KeyboardEvent) {
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
        e.preventDefault()
        show(e.key === 'ArrowDown' ? 'first' : 'last')
      },
    },
    menu: {
      id, ref: menu, popover: 'auto' as const, role: 'menu', onKeyDown: navigate,
      onBeforeToggle(e: { newState: string; target: EventTarget }) {
        if (e.target === menu.current && e.newState === 'closed') show(undefined)
      },
    },
  }
}

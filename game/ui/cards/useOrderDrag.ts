import { useLayoutEffect, useRef, useState, type MouseEvent, type PointerEvent as Press } from 'react'

export const dragHint = 'Hold at an edge to scroll. Drop outside the list to cancel.'

// Only numbered handles capture a pointer. Keep edits local until the drop
// so an interrupted drag can never change the order the player confirms.
export function useOrderDrag(
  position: (list: HTMLOListElement, x: number, y: number) => number,
  drop: (from: number, to: number) => void,
  disabled = false,
  tap?: (from: number) => void,
  preview?: {
    scope: string
    start(list: HTMLOListElement, from: number, y: number): { track(y: number, to: number): void; finish(settle: boolean): void }
  },
) {
  const list = useRef<HTMLOListElement>(null)
  const [drag, show] = useState<{ from: number; to: number }>()
  const active = useRef<() => void>(undefined)
  const handlePress = useRef(false)
  useLayoutEffect(() => () => active.current?.(), [disabled, preview?.scope])

  function grab(e: Press, from: number) {
    if (disabled || active.current || !e.isPrimary || e.button !== 0) return
    const el = list.current!, start = e.nativeEvent
    // An inline order shares its scroll area with the rest of the decision.
    // In a card picker the list itself is the scroll area.
    let area: HTMLElement = el
    for (let node: HTMLElement | null = el; node; node = node.parentElement) {
      if ((node === el || node.scrollHeight > node.clientHeight) && /auto|scroll/.test(getComputedStyle(node).overflowY)) {
        area = node
        break
      }
    }
    const top = area.scrollTop
    const motion = preview?.start(el, from, start.clientY)
    const events = new AbortController()
    const options = { signal: events.signal, capture: true }
    let point = start, frame = 0, to = from
    handlePress.current = true
    el.setPointerCapture(start.pointerId)
    show({ from, to })

    function aim(p: PointerEvent, scroll: boolean) {
      const box = el.getBoundingClientRect()
      const visible = area === el ? box : area.getBoundingClientRect()
      const first = Math.max(box.top, visible.top), last = Math.min(box.bottom, visible.bottom)
      const { clientX: x, clientY: y } = p
      if (x < box.left || x > box.right || y < first || y > last) return -1
      if (scroll) {
        const before = area.scrollTop
        if (y < visible.top + 22 && (area === el || box.top < visible.top)) area.scrollTop -= 7
        else if (y > visible.bottom - 22 && (area === el || box.bottom > visible.bottom)) area.scrollTop += 7
        if (area.scrollTop !== before) frame = requestAnimationFrame(track)
      }
      // Keep the last preview across the narrow gaps between cards.
      const next = position(el, x, y)
      return next < 0 ? to : next
    }
    function track() {
      frame = 0
      const next = aim(point, true)
      motion?.track(point.clientY, next)
      if (next === to) return
      to = next
      show({ from, to })
    }
    function stationary(p: PointerEvent) {
      return point === start && Math.hypot(p.clientX - start.clientX, p.clientY - start.clientY) < 5
    }
    function finish(settle = true) {
      events.abort()
      active.current = undefined
      cancelAnimationFrame(frame)
      if (el.hasPointerCapture(start.pointerId)) el.releasePointerCapture(start.pointerId)
      motion?.finish(settle)
      show(undefined)
    }
    function cancel() {
      finish()
      area.scrollTop = top
    }
    // If the list is replaced mid-gesture, discard the preview without
    // animating or restoring the old scroll position over the new list.
    active.current = motion ? () => finish(false) : cancel
    el.addEventListener('pointermove', p => {
      if (p.pointerId !== start.pointerId || stationary(p)) return
      point = p
      if (!frame) frame = requestAnimationFrame(track)
    }, options)
    // Scrolling under a stationary pointer is neither a tap nor a drop.
    area.addEventListener('scroll', () => {
      if (point !== start && !frame) frame = requestAnimationFrame(track)
    }, options)
    el.addEventListener('pointerup', p => {
      if (p.pointerId !== start.pointerId) return
      if (stationary(p)) {
        finish()
        if (area.scrollTop === top) tap?.(from)
        return
      }
      const next = aim(p, false)
      if (next < 0) return cancel()
      finish()
      drop(from, next)
    }, options)
    el.addEventListener('pointercancel', p => { if (p.pointerId === start.pointerId) cancel() }, options)
    el.addEventListener('lostpointercapture', p => { if (p.pointerId === start.pointerId) cancel() }, options)
    window.addEventListener('blur', cancel, { signal: events.signal })
    if (motion) window.addEventListener('resize', cancel, { signal: events.signal })
    window.addEventListener('keydown', key => {
      if (key.key === 'Escape') {
        key.preventDefault()
        key.stopPropagation()
      }
      cancel()
    }, options)
  }
  // After touchend the browser may synthesize a click on a button that
  // scrolled under the handle, even with the pointer captured by the list.
  const guards = {
    onPointerDownCapture() { handlePress.current = false },
    onClickCapture(e: MouseEvent) {
      if (handlePress.current && e.detail) {
        e.preventDefault()
        e.stopPropagation()
      }
    },
  }
  return { list, drag, grab, guards }
}

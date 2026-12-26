import { useLayoutEffect, useRef, type MouseEvent, type PointerEvent } from 'react'
import type { RecapEntry } from './recapEntries.ts'

type Press = {
  id: number; x: number; y: number; time: number; bar: HTMLElement
  moving?: boolean; still?: boolean
}

// Keep the native target for taps and glossary holds. Only take over after
// movement, and never let a release dismiss an update that arrived mid-drag.
export function useRecapSwipe(lines: RecapEntry[], dismiss: () => void) {
  const press = useRef<Press>(undefined)
  const consumed = useRef(false)
  function reset() {
    press.current?.bar.style.removeProperty('translate')
    press.current = undefined
  }
  // The original pointer target can disappear before its release bubbles.
  useLayoutEffect(() => {
    if (press.current) {
      consumed.current = true
      reset()
    }
  }, [lines])
  function down(e: PointerEvent<HTMLDivElement>) {
    if (!e.isPrimary) {
      consumed.current = true
      reset()
      return
    }
    if (e.button !== 0 || (e.target as Element).closest('.statTip')) return
    consumed.current = false
    press.current = { id: e.pointerId, x: e.clientX, y: e.clientY, time: e.timeStamp, bar: e.currentTarget }
    if (e.pointerType === 'mouse' && e.isTrusted) (e.target as Element).setPointerCapture(e.pointerId)
  }
  function move(e: PointerEvent<HTMLDivElement>) {
    const p = press.current
    if (!p || p.id !== e.pointerId) return
    const x = e.clientX - p.x, y = e.clientY - p.y
    if (!p.moving) {
      if (Math.hypot(x, y) <= (e.pointerType === 'touch' ? 10 : 6)) return
      consumed.current = p.moving = true
      p.still = document.documentElement.classList.contains('still') || matchMedia('(prefers-reduced-motion: reduce)').matches
    }
    if (!p.still)
      e.currentTarget.style.translate = Math.abs(x) >= Math.abs(y) ? x + 'px' : '0 ' + Math.min(y, 0) + 'px'
  }
  function end(e: PointerEvent<HTMLDivElement>) {
    const p = press.current
    if (!p || p.id !== e.pointerId) return
    reset()
    const x = Math.abs(e.clientX - p.x), y = p.y - e.clientY
    const distance = x >= Math.abs(y) ? x : y
    if (e.type !== 'pointerup') {
      consumed.current = true
      return
    }
    if (distance >= 42 || (distance >= 24 && e.timeStamp - p.time < 200)) {
      consumed.current = true
      dismiss()
    }
  }
  function click(e: MouseEvent<HTMLDivElement>) {
    if (consumed.current && e.detail) {
      e.preventDefault()
      e.stopPropagation()
    }
  }
  return { onPointerDown: down, onPointerMove: move, onPointerUp: end, onPointerCancel: end, onLostPointerCapture: end, onClickCapture: click }
}

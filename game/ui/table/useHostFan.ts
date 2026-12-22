import { useLayoutEffect, useRef, type RefObject } from 'react'
import { placeFan, decisionAreas, type Placement } from './fanPlacement.ts'
import { focusTarget } from './focus.ts'
import { useTableEvents } from './useTableEvents.ts'

export type FanTarget = { uid: string; anchor: HTMLButtonElement; timeline: string; pin: boolean }

function trigger(target: FanTarget) {
  return target.anchor.isConnected ? target.anchor :
    document.querySelector<HTMLElement>(':is(.arena, .scoreTray, .pile) [data-host="' + CSS.escape(target.uid) + '"]')
}

export function useHostFan(ref: RefObject<HTMLElement | null>, target: FanTarget, close: () => void, reviewing: boolean) {
  const placed = useRef<Placement>(undefined)
  const origin = useRef<DOMRect>(undefined)
  const focused = useRef<{ el: HTMLElement; index: number }>(undefined)
  const observer = useRef<ResizeObserver>(undefined)
  const { dismiss, place, inside } = useTableEvents({
    dismiss() {
      close()
      trigger(target)?.focus({ preventScroll: true })
    },
    place() {
      // An advance from the inspector clears the host selection and
      // removes the link. Hold that spot until the viewport changes.
      if (target.anchor.isConnected) origin.current = target.anchor.getBoundingClientRect()
      const rect = origin.current ?? trigger(target)?.getBoundingClientRect()
      if (!rect || !ref.current?.querySelector('[data-host-slot]')) return
      placed.current = placeFan(ref.current, rect, placed.current, reviewing)
    },
    inside(el: Element) {
      return ref.current?.contains(el) || trigger(target)?.contains(el) ||
        !!el.closest('dialog[open]') || !!el.closest(decisionAreas)
    },
  })
  useLayoutEffect(() => {
    place()
    if (focused.current && !focused.current.el.isConnected && document.activeElement === document.body) {
      // A card just left the fan. Keep keyboard focus in that slot (or
      // the last remaining one), including in a scrolled row.
      const faces = ref.current?.querySelectorAll<HTMLElement>('[data-host-slot] .face')
      const next = faces?.[Math.min(focused.current.index, faces.length - 1)] ?? trigger(target) ??
        (ref.current?.closest('dialog[open]') ?? document).querySelector<HTMLElement>(':is(.arena, .scoreTray, .pile) .face[data-uid="' + CSS.escape(target.uid) + '"]')
      focused.current = undefined
      // placeFan already checked for overflow. Avoid forcing another layout
      // with scrollIntoView when every remaining card is on screen.
      if (next?.closest('.hostFanScroll[data-scroll]')) focusTarget(next)
      else next?.focus({ preventScroll: true })
    }
  })
  useLayoutEffect(() => {
    const panel = ref.current!
    const abort = new AbortController()
    const options = { capture: true, signal: abort.signal }
    let leaving: number | undefined
    const stay = () => { window.clearTimeout(leaving); leaving = undefined }
    // Layout can shrink out from under a stationary cursor. Only real
    // pointer travel dismisses a hover fan, never a receipt or reflow.
    if (!target.pin) window.addEventListener('pointermove', e => {
      if (e.pointerType !== 'mouse' || e.buttons) return
      if (inside(e.target as Element)) stay()
      else if (!leaving) leaving = window.setTimeout(close, 270)
    }, options)
    window.addEventListener('pointerdown', e => {
      stay()
      if (!inside(e.target as Element)) close()
    }, options)
    window.addEventListener('focusin', e => {
      const el = e.target as HTMLElement
      if (panel.contains(el)) {
        const slot = el.closest('[data-host-slot]')
        focused.current = { el, index: slot ? [...slot.parentElement!.children].indexOf(slot) : 0 }
      } else focused.current = undefined
      if (inside(el)) stay()
      else if (el.matches(':focus-visible')) close()
    }, options)
    window.addEventListener('keydown', e => {
      if (e.key !== 'Escape' || panel.closest('dialog[open]') !== document.activeElement?.closest('dialog[open]') ||
          panel.hasAttribute('data-yield')) return
      e.preventDefault()
      e.stopPropagation()
      dismiss()
    }, options)
    window.addEventListener('resize', () => { origin.current = undefined; placed.current = undefined; place() }, options)
    window.addEventListener('scroll', e => {
      if (e.target instanceof Node && panel.contains(e.target)) return
      if (e.target instanceof Element && e.target.contains(target.anchor)) placed.current = undefined
      place()
    }, options)
    let frame: number
    const sizes = new ResizeObserver(() => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(place)
    })
    observer.current = sizes
    sizes.observe(panel)
    if (target.pin) panel.querySelector('button')?.focus({ preventScroll: true })
    return () => { abort.abort(); sizes.disconnect(); cancelAnimationFrame(frame); stay() }
  }, [target, close, dismiss, inside, place, ref])
  // A new decision can replace the task, then grow again when its
  // artwork loads. Observing an unchanged node is a no-op.
  const watched = useRef<Element[]>([])
  useLayoutEffect(() => {
    const areas = [...document.querySelectorAll(decisionAreas)]
    for (const el of watched.current) if (!areas.includes(el)) observer.current!.unobserve(el)
    for (const el of areas) observer.current!.observe(el)
    watched.current = areas
  })
  return dismiss
}

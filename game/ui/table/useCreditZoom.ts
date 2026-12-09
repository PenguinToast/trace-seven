import { useEffect, useEffectEvent, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import type { AgendaMoment } from './matchStats.ts'

export type TimelinePosition = { step: number; award?: AgendaMoment; start: number; end: number }
type Point = { x: number; y: number }
type Gesture = {
  position: TimelinePosition
  x: number
  mode: 'seek' | 'pan' | 'range' | 'pinch'
  dragged?: boolean
  distance?: number
  award?: AgendaMoment
}

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n))
const span = (p: TimelinePosition) => p.end - p.start
const stepAt = (p: TimelinePosition, fraction: number) => p.start + fraction * span(p)

export function useCreditZoom(p: TimelinePosition, last: number, agendas: AgendaMoment[], choose: (p: TimelinePosition) => void) {
  const plot = useRef<HTMLDivElement>(null)
  const scale = useRef<HTMLDivElement>(null)
  const points = useRef(new Map<number, Point>())
  const gesture = useRef<Gesture>(undefined)
  const [range, setRange] = useState<[number, number]>()
  const zoomed = span(p) < last
  function fraction(client: number) {
    const box = scale.current!.getBoundingClientRect()
    return clamp((client - box.left) / box.width, 0, 1)
  }
  // Keep the selected move visible. Fractional window edges make a slow
  // pinch or trackpad gesture smooth even near individual decisions.
  function windowAt(base: TimelinePosition, width: number, anchor: number, fraction: number) {
    width = clamp(width, Math.min(last, 2), last)
    const start = clamp(anchor - width * fraction, 0, last - width)
    const end = start + width
    const step = clamp(base.step, Math.ceil(start), Math.floor(end))
    choose({ start, end, step, award: step === base.step ? base.award : undefined })
  }
  function seek(n: number, award?: AgendaMoment) {
    const step = clamp(n, 0, last)
    if (step < p.start || step > p.end) windowAt({ ...p, step, award }, span(p), step, .5)
    else choose({ ...p, step, award })
  }
  function zoom(factor: number, f: number) {
    windowAt(p, span(p) / factor, stepAt(p, f), f)
  }
  function reset() { choose({ ...p, start: 0, end: last }) }
  const wheel = useEffectEvent((e: WheelEvent) => {
    if (last <= 2 || !e.deltaY || (!zoomed && e.deltaY > 0 && !e.ctrlKey)) return
    e.preventDefault()
    const delta = e.deltaY * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 200 : 1)
    zoom(Math.exp(clamp(-delta * (e.ctrlKey ? .015 : .004), -1, 1)), fraction(e.clientX))
  })
  // WebKit can deliver a trackpad pinch as a cumulative scale with no
  // touch pointers. Leave touchscreen pinches to the pointer handlers.
  const trackpad = useRef<{ base: TimelinePosition; anchor: number }>(undefined)
  const onScale = useEffectEvent((event: Event) => {
    const e = event as Event & { clientX: number; scale: number }
    if (last <= 2 || points.current.size) return
    e.preventDefault()
    if (e.type === 'gesturestart') trackpad.current = { base: p, anchor: e.clientX ? fraction(e.clientX) : .5 }
    if (e.type === 'gestureend') trackpad.current = undefined
    if (e.type === 'gesturechange' && trackpad.current && e.scale > 0) {
      const { base, anchor } = trackpad.current
      windowAt(base, span(base) / e.scale, stepAt(base, anchor), anchor)
    }
  })
  useEffect(() => {
    const el = plot.current!
    const events = new AbortController()
    const options = { passive: false, signal: events.signal }
    el.addEventListener('wheel', wheel, options)
    for (const name of ['gesturestart', 'gesturechange', 'gestureend']) el.addEventListener(name, onScale, options)
    return () => events.abort()
  }, [])

  function key(e: KeyboardEvent, replay: () => void) {
    if (e.altKey || e.ctrlKey || e.metaKey) return
    const f = (p.step - p.start) / (span(p) || 1)
    const dir = e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -1 : 1
    if (e.key.startsWith('Arrow')) {
      if (e.shiftKey) {
        const current = p.award ?? agendas.findLast(a => a.step === p.step)
        const next = current ? agendas[agendas.indexOf(current) + dir]
          : dir < 0 ? agendas.findLast(a => a.step < p.step) : agendas.find(a => a.step > p.step)
        if (next) seek(next.step, next)
      } else seek(p.step + dir)
    } else if (e.key === 'Home') seek(0)
    else if (e.key === 'End') seek(last)
    else if (e.key === '+' || e.key === '=') zoom(2, f)
    else if (e.key === '-') zoom(.5, f)
    else if (e.key === '0') reset()
    else if (e.key === 'Enter' || e.key === ' ') replay()
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  function track(e: PointerEvent) {
    points.current.set(e.pointerId, { x: e.clientX, y: e.clientY })
  }
  function pinch() {
    const [a, b] = points.current.values()
    return { x: (a.x + b.x) / 2, distance: Math.max(4, Math.hypot(a.x - b.x, a.y - b.y)) }
  }
  function down(e: PointerEvent<HTMLDivElement>) {
    if (e.button !== 0 || points.current.size >= 2) return
    e.preventDefault()
    e.currentTarget.querySelector<HTMLElement>('[role=slider]')?.focus({ preventScroll: true })
    e.currentTarget.setPointerCapture(e.pointerId)
    track(e)
    if (points.current.size === 2) {
      setRange(undefined)
      gesture.current = { mode: 'pinch', position: p, ...pinch() }
    } else {
      const target = e.target as HTMLElement
      const flag = target.closest<HTMLElement>('[data-award]')
      gesture.current = { position: p, x: e.clientX, award: flag ? agendas[Number(flag.dataset.award)] : undefined,
        mode: e.shiftKey || target.closest('.creditAxis') ? 'range' : zoomed ? 'pan' : 'seek' }
    }
  }
  function move(e: PointerEvent<HTMLDivElement>) {
    const g = gesture.current
    if (!points.current.has(e.pointerId) || !g) return
    track(e)
    const base = g.position, origin = fraction(g.x), here = fraction(e.clientX)
    if (g.mode === 'pinch') {
      const now = pinch()
      windowAt(base, span(base) * g.distance! / now.distance, stepAt(base, origin), fraction(now.x))
    } else if (g.dragged || Math.abs(g.x - e.clientX) > 5) {
      g.dragged = true
      if (g.mode === 'range') setRange([Math.min(origin, here), Math.max(origin, here)])
      else if (g.mode === 'pan') windowAt(base, span(base), stepAt(base, origin), here)
      else seek(Math.round(stepAt(base, here)))
    }
  }
  function end(e: PointerEvent<HTMLDivElement>) {
    if (!points.current.delete(e.pointerId)) return
    const g = gesture.current
    gesture.current = undefined
    setRange(undefined)
    if (!g || g.mode === 'pinch' || e.type !== 'pointerup') return
    const here = stepAt(g.position, fraction(e.clientX))
    if (!g.dragged) {
      if (g.award) seek(g.award.step, g.award)
      else seek(clamp(Math.round(here), Math.ceil(p.start), Math.floor(p.end)))
    } else if (g.mode === 'range') {
      const origin = stepAt(g.position, fraction(g.x))
      windowAt(p, Math.abs(origin - here), (origin + here) / 2, .5)
    }
  }
  return { plot, scale, zoomed, reset, range, seek, key, events: {
    onPointerDown: down, onPointerMove: move, onPointerUp: end, onPointerCancel: end, onLostPointerCapture: end,
    onDoubleClick: (e: { clientX: number }) => zoomed ? reset() : zoom(2, fraction(e.clientX)),
  } }
}

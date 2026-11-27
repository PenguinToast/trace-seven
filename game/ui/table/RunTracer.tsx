import { useLayoutEffect, useRef } from 'react'
import './runTracer.css'

type Props = { count: number; progress: { iceAhead: number; reached: boolean }; fromTop: boolean }

export function RunTracer({ count, progress, fromTop }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const { reached, iceAhead } = progress
  const step = reached ? count + 1 : count - iceAhead

  // Each new decision can spread out selectable ice within a fixed bank.
  useLayoutEffect(() => {
    const rail = ref.current!
    const site = rail.parentElement!
    const bank = site.querySelector('.icebank')!
    const roots = site.querySelector('.roots')!
    function layout() {
      // Use slot edges, not card centers. Stacked ice overlaps, and the
      // faces rotate and scale on hover. All distances stay local on scroll.
      const { top, height } = rail.getBoundingClientRect()
      const root = roots.getBoundingClientRect()
      const slots = Array.from(bank.querySelectorAll(':scope > div'), el => el.getBoundingClientRect())
      if (!fromTop) slots.reverse()
      const stops = slots.map(s => fromTop ? s.top : s.bottom)
      const last = slots.at(-1)
      const start = fromTop ? top + 4 : top + height - 4
      stops.push(last ? (fromTop ? last.bottom : last.top) : (fromTop ? root.top : root.bottom))
      const end = root.top + root.height / 2
      stops.push(end)
      const y = stops[step]
      rail.style.setProperty('--track-top', Math.min(start, end) - top + 'px')
      rail.style.setProperty('--track-length', Math.abs(end - start) + 'px')
      rail.style.setProperty('--run-fill', String(end === start ? 0 : (y - start) / (end - start)))
      rail.style.setProperty('--marker-y', y - top + 'px')
      rail.querySelectorAll('b').forEach((mark, i) => { mark.style.top = stops[i] - top + 'px' })
    }
    layout()
    const observer = new ResizeObserver(layout)
    for (const el of [site, roots, bank]) observer.observe(el)
    return () => observer.disconnect()
  }, [progress, count, fromTop, step])

  return (
    <div ref={ref} className="runTracer" role="img"
      aria-label={reached ? 'Runner reached the server' : iceAhead ? iceAhead + ' ice ahead of the Runner' : 'No ice ahead of the Runner'}
      data-reached={reached || undefined}>
      <span className="runTrack" />
      {Array.from({ length: count + 2 }, (_, i) =>
        <b key={i} data-lit={i <= step || undefined} data-current={i === step || undefined} />)}
      <span className="runMarker"><svg viewBox="0 0 20 20"><path d="M4 13l6-6 6 6" /></svg></span>
    </div>
  )
}

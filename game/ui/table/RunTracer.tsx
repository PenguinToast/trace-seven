import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffectEvent, useLayoutEffect, useRef } from 'react'
import type { RunTraversal } from '../../types.ts'
import { runRoute } from './runRoute.ts'
import { observeLayout } from './observeLayout.ts'
import './runTracer.css'

type Props = { count: number; progress: RunTraversal; fromTop: boolean }

export function RunTracer({ count, progress, fromTop }: Props) {
  const { t, translate } = useLanguage()
  const ref = useRef<HTMLDivElement>(null)
  const { reached, iceAhead } = progress
  const step = reached ? count + 1 : count - iceAhead

  const layout = useEffectEvent(() => {
    const rail = ref.current!
    const site = rail.parentElement!
    const bank = site.querySelector('.icebank')!
    const roots = site.querySelector('.roots')!
    const { top, height } = rail.getBoundingClientRect()
    const { stops, end } = runRoute(bank, roots, fromTop)
    const start = fromTop ? top + 4 : top + height - 4
    const y = stops[step]
    rail.style.setProperty('--track-top', Math.min(start, end) - top + 'px')
    rail.style.setProperty('--track-length', Math.abs(end - start) + 'px')
    const fill = (at: number) => String(end === start ? 0 : (at - start) / (end - start))
    rail.style.setProperty('--run-fill', fill(y))
    rail.style.setProperty('--marker-y', y - top + 'px')
    if (progress.bypassed && step > 0) {
      rail.style.setProperty('--from-y', stops[step - 1] - top + 'px')
      rail.style.setProperty('--from-fill', fill(stops[step - 1]))
    }
    rail.querySelectorAll('b').forEach((mark, i) => { mark.style.top = stops[i] - top + 'px' })
  })

  // The initial fit runs before paint. Keep following each decision
  // even when the bank stays the same size.
  useLayoutEffect(() => {
    if (ref.current!.hasAttribute('style')) layout()
  }, [progress, count, fromTop, step])
  useLayoutEffect(() => {
    const site = ref.current!.parentElement!
    // A rotation can change the desk and the server in the same frame.
    // Let WebKit finish delivering both sizes before moving the rail.
    return observeLayout(layout, site, ...site.querySelectorAll(':scope > :is(.roots, .icebank)'))
  }, [])

  return (
    <div ref={ref} className="runTracer" role="img"
      aria-label={reached ? t('Runner reached the server') : iceAhead ? translate(msg('{0} ice ahead of the Runner', iceAhead)) : t('No ice ahead of the Runner')}
      data-reached={reached || undefined}>
      <span className="runTrack" />
      {Array.from({ length: count + 2 }, (_, i) =>
        <b key={i} data-lit={i <= step || undefined} data-current={i === step || undefined} />)}
      <span className="runMarker"><svg viewBox="0 0 20 20"><path d="M4 13l6-6 6 6" /></svg></span>
    </div>
  )
}

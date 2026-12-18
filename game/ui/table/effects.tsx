import { duration } from '../animationSpeed.ts'
import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import type { View } from '../../types.ts'
import { boreholeWin, boreholeWinMs } from './boundaryPolicy.ts'
import { BoreholeWin } from './BoreholeWin.tsx'

export function VictoryPulse({ view, timeline }: { view: View; timeline: string }) {
  const pulse = useRef<HTMLDivElement>(null)
  const previous = useRef(view.winner)
  const [burst, setBurst] = useState(0)
  const skip = useCallback(() => setBurst(0), [])

  useLayoutEffect(() => {
    const old = previous.current
    previous.current = view.winner
    const ring = pulse.current!
    if (document.documentElement.classList.contains('still')) return
    const side = view.winner
    if (!side || old || ring.closest('[data-seek]')) return
    if (boreholeWin(view)) {
      const ms = duration(boreholeWinMs)
      setBurst(ms)
      const end = window.setTimeout(skip, ms)
      return () => { window.clearTimeout(end); skip() }
    }
    ring.style.left = '50vw'
    ring.style.top = '50dvh'
    ring.style.color = side === 'corp' ? '#ffb367' : '#66ffe3'
    ring.getAnimations().forEach((a) => a.cancel())
    const animation = ring.animate(
      [
        { opacity: 0.92, transform: 'scale(.12)' },
        { opacity: 0, transform: 'scale(3)' },
      ],
      { duration: duration(720), easing: 'cubic-bezier(.16,.7,.21,1)' },
    )
    animation.id = 'boardMotion'
    return () => animation.cancel()
  }, [view.winner, timeline])

  return (
    <div className="circuit" aria-hidden="true">
      <div className="pulse" ref={pulse} />
      {burst > 0 && <BoreholeWin ms={burst} skip={skip} replay />}
    </div>
  )
}

import { duration } from '../animationSpeed.ts'
import { useLayoutEffect, useRef } from 'react'
import type { View } from '../../types.ts'

export function VictoryPulse({ view, timeline }: { view: View; timeline: string }) {
  const pulse = useRef<HTMLDivElement>(null)
  const previous = useRef(view.winner)

  useLayoutEffect(() => {
    const old = previous.current
    previous.current = view.winner
    const ring = pulse.current!
    if (document.documentElement.classList.contains('still')) return
    const side = view.winner
    if (!side || old || ring.closest('[data-seek]')) return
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
    </div>
  )
}

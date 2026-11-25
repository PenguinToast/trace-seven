import { useLayoutEffect, useRef } from 'react'
import type { View } from '../../types.ts'

// Only measure at changes of layout. The browser animates transforms and
// opacity without a fullscreen render pass or a JS animation loop.
export function Circuit({ view }: { view: View }) {
  const pulse = useRef<HTMLDivElement>(null)
  const route = useRef<HTMLDivElement>(null)
  const previous = useRef(view)

  useLayoutEffect(() => {
    const old = previous.current
    previous.current = view
    const ring = pulse.current!
    if (document.documentElement.classList.contains('still')) return
    const side =
      view.winner ||
      (['runner', 'corp'] as const).find(
        (s) => old[s].points !== view[s].points || old[s].credits !== view[s].credits,
      )
    if (!side) return
    const score = old[side].points !== view[side].points
    const box = document
      .querySelector('.pilot.' + side + (score ? ' .track' : ' .money'))
      ?.getBoundingClientRect()
    if (!box) return
    ring.style.left = (view.winner ? innerWidth / 2 : box.x + box.width / 2) + 'px'
    ring.style.top = (view.winner ? innerHeight / 2 : box.y + box.height / 2) + 'px'
    ring.style.color = side === 'corp' ? '#ffb367' : '#66ffe3'
    ring.getAnimations().forEach((a) => a.cancel())
    ring.animate(
      [
        { opacity: 0.92, transform: 'scale(.12)' },
        { opacity: 0, transform: 'scale(' + (view.winner ? 3 : score ? 1.5 : 1) + ')' },
      ],
      { duration: 720, easing: 'cubic-bezier(.16,.7,.21,1)' },
    )
  }, [view])

  useLayoutEffect(() => {
    const line = route.current
    if (!line) return
    function layout() {
      const site = document.querySelector('.site.invasion')
      const a = site?.getBoundingClientRect()
      const visible = site?.closest('.serverrow')?.getBoundingClientRect()
      const b = document.querySelector('.runphase')?.getBoundingClientRect()
      if (!line) return
      if (!a || !b || !visible) {
        line.hidden = true
        return
      }
      // A tall ice stack can extend past the divider when scrolled.
      const fromTop = view.side === 'corp'
      const y = fromTop ? b.bottom : b.top
      const x = a.x + a.width / 2,
        origin = b.x + b.width / 2
      line.hidden = x < visible.left || x > visible.right
      const dy = (fromTop ? Math.max(a.top, visible.top) : Math.min(a.bottom, visible.bottom)) - y
      line.style.left = origin + 'px'
      line.style.top = y + 'px'
      line.style.width = Math.abs(x - origin) + 'px'
      line.style.height = Math.abs(dy) + 'px'
      line.style.transform = 'scale(' + (x < origin ? -1 : 1) + ',' + (dy < 0 ? -1 : 1) + ')'
      line.style.setProperty('--distance', Math.abs(x - origin) + 'px')
    }
    layout()
    let id = 0
    const schedule = () => {
      if (!id)
        id = requestAnimationFrame(() => {
          id = 0
          layout()
        })
    }
    window.addEventListener('resize', schedule)
    window.addEventListener('scroll', schedule, true)
    return () => {
      cancelAnimationFrame(id)
      window.removeEventListener('resize', schedule)
      window.removeEventListener('scroll', schedule, true)
    }
  }, [view])
  return (
    <div className="circuit" aria-hidden="true">
      {view.run && <div className="route" ref={route} />}
      <div className="pulse" ref={pulse} />
    </div>
  )
}

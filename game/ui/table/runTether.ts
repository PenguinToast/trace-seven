import { useLayoutEffect } from 'react'
import { duration } from '../animationSpeed.ts'
import { clearOnInteraction, installedSelector, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import './runTether.css'

// Meet the facing edges. Both seats see the light travel from tool to ice.
// Signal continues from there to the subroutines that actually broke.
export function tether(svg: SVGSVGElement, moves: Animation[], from: DOMRect, to: DOMRect, ms: number, delay = 0) {
  const up = midY(from) > midY(to)
  const x = midX(from), y = up ? from.top : from.bottom
  const tx = midX(to), ty = up ? to.bottom : to.top
  const bend = (y + ty) / 2
  const d = `M${x} ${y} C${x} ${bend} ${tx} ${bend} ${tx} ${ty}`
  trace(svg, moves, d, delay, ms)
  const tip = document.createElementNS(svgNS, 'circle')
  tip.setAttribute('r', '3')
  tip.classList.add('tetherTip')
  tip.style.offsetPath = 'path("' + d + '")'
  svg.append(tip)
  moves.push(tip.animate([
    { offsetDistance: '0%', opacity: 0 },
    { offsetDistance: '25%', opacity: 1, offset: .15 },
    { offsetDistance: '100%', opacity: 1, offset: .57 },
    { offsetDistance: '100%', opacity: 0 },
  ], { duration: duration(ms), delay: duration(delay), fill: 'backwards' }))
}

// Don't repeat the cue as the same tool pumps or pays. A new breaker
// gets its cue on landing, without delaying input or the next decision.
export function useRunTether(source: string | undefined, ice: string | undefined, reviewing: boolean, timeline: string) {
  useLayoutEffect(() => {
    if (!source || !ice || source === ice || document.documentElement.classList.contains('still')) return
    const card = document.querySelector<HTMLElement>('.arena .rig ' + installedSelector(source))
    const target = document.querySelector('.icebank .face.encounter[data-uid="' + CSS.escape(ice) + '"]')
    if (!card || !target) return
    let clear: (() => void) | undefined
    const show = () => {
      if (card.matches('[data-installing], [data-preparing]')) {
        arrival.observe(card, { attributeFilter: ['data-installing', 'data-preparing'] })
        return
      }
      arrival.disconnect()
      if (document.documentElement.classList.contains('still') || document.querySelector('dialog[open]')) return
      const start = visibleBox(card), end = visibleBox(target)
      if (!start || !end) return
      const svg = document.createElementNS(svgNS, 'svg')
      svg.classList.add('breakSignal', 'runTether')
      svg.setAttribute('aria-hidden', 'true')
      card.closest('.table')!.append(svg)
      const moves: Animation[] = []
      tether(svg, moves, start, end, 230)
      moves.forEach(a => { a.id = 'boardMotion' })
      clear = clearOnInteraction(moves.at(-1)!, () => {
        moves.forEach(a => a.cancel())
        svg.remove()
      })
    }
    const arrival = new MutationObserver(show)
    const frame = requestAnimationFrame(show)
    return () => {
      cancelAnimationFrame(frame)
      arrival.disconnect()
      clear?.()
    }
  }, [timeline, ice, source, reviewing])
}

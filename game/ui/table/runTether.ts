import { useLayoutEffect, useRef } from 'react'
import { duration } from '../animationSpeed.ts'
import { gliding } from './glide.ts'
import { installedSelector, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect, clearFlight } from './motionLifecycle.ts'
import { type Curve, runCurve, runTrail } from './runTrail.ts'
import './runTether.css'

// An accessed card has a public encounter portrait but no installed tile.
// Never aim at the hidden source in HQ or R&D.
export function encounterTarget(uid: string) {
  return document.querySelector<HTMLElement>('.arena ' + installedSelector(uid)) ??
    document.querySelector<HTMLElement>('.task[data-ice="' + CSS.escape(uid) + '"] .inlineIce .pickPortrait')
}

// Meet the facing edges. Both seats see the light travel from tool to ice.
// Signal continues from there to the subroutines that actually broke.
function route(from: DOMRect, to: DOMRect): Curve {
  const up = midY(from) > midY(to)
  const x = midX(from), y = up ? from.top : from.bottom
  const tx = midX(to), ty = up ? to.bottom : to.top
  const bend = (y + ty) / 2
  return [x, y, bend, bend, tx, ty]
}

export function tether(svg: SVGSVGElement, moves: Animation[], from: DOMRect, to: DOMRect, ms: number, delay = 0) {
  const d = runCurve(route(from, to))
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
export function useRunTether(source: string | undefined, ice: string | undefined, reviewing: boolean, timeline: string, revision: number) {
  const cancel = useRef<(() => void) | undefined>(undefined)
  // A reply in the same encounter can supersede a cue before launch.
  useLayoutEffect(() => () => cancel.current?.(), [revision])
  useLayoutEffect(() => {
    if (!source || !ice || source === ice || document.documentElement.classList.contains('still')) return
    const card = document.querySelector<HTMLElement>('.arena .rig ' + installedSelector(source))
    const target = encounterTarget(ice)
    if (!card || !target) return
    // A compact board pans to the encounter and can move both rows.
    // Sample once after they settle, so the first scroll doesn't cut
    // the light short and an offscreen anchor never starts a trail.
    const stop = afterBoardScroll([card, target], () => {
      if (document.querySelector('dialog[open]')) return
      const start = visibleBox(card), end = visibleBox(target)
      if (!start || !end) return
      const table = card.closest('.table')!
      const clear = runTrail(route(start, end), table, 230)
      if (clear) return clear
      const svg = document.createElementNS(svgNS, 'svg')
      svg.classList.add('breakSignal', 'runTether')
      svg.setAttribute('aria-hidden', 'true')
      appendEffect(table, svg)
      const moves: Animation[] = []
      tether(svg, moves, start, end, 230)
      return clearFlight(svg, moves)
    }, {
      cancelOnReframe: true,
      ready: () => !card.isConnected || !target.isConnected ||
        (!card.matches('[data-installing], [data-preparing]') && !gliding(card) && !gliding(target)),
    })
    cancel.current = stop
    return () => {
      stop?.()
      cancel.current = undefined
    }
  }, [timeline, ice, source, reviewing])
}

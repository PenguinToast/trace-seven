import { duration } from '../animationSpeed.ts'
import { svgNS } from './motionElements.ts'

export type CreditFlight = { layer: HTMLElement; svg: SVGSVGElement; moves: Animation[] }

// Each track has a faint fixed rail and a short bright packet. All the
// branches arrive together regardless of their length or the payout size.
export function creditTrack({ svg, moves }: CreditFlight, d: string, start: number, end: number) {
  for (const [kind, width] of [['rail', 1], ['glow', 5], ['core', 1.7]] as const) {
    const path = document.createElementNS(svgNS, 'path')
    path.classList.add(kind)
    path.setAttribute('d', d)
    path.setAttribute('pathLength', '100')
    path.setAttribute('stroke-width', String(width))
    svg.append(path)
    if (kind === 'rail') {
      moves.push(path.animate([
        { opacity: 0 }, { opacity: .46, offset: .21 }, { opacity: .46, offset: .72 }, { opacity: 0 },
      ], duration(550)))
    } else {
      const opacity = kind === 'glow' ? .33 : 1
      moves.push(path.animate([
        { strokeDashoffset: 31, opacity: 0 }, { opacity, offset: .09 },
        { opacity, offset: .89 }, { strokeDashoffset: -100, opacity: 0 },
      ], { delay: duration(start), duration: duration(end - start) }))
    }
  }
}

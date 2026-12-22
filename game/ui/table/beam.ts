import { duration } from '../animationSpeed.ts'
import './beam.css'

type Point = [x: number, y: number]

// The light travels along a polyline. Size and rotate each section once.
// Only its transform and opacity change while the board is animating.
export function beam(name: 'accessBeam' | 'advanceTrail' | 'runBranch', moves: Animation[],
  points: Point[], delay: number, ms: number) {
  const layer = document.createElement('div')
  layer.className = name
  layer.setAttribute('aria-hidden', 'true')
  const lengths = points.slice(1).map(([x, y], i) => Math.hypot(x - points[i][0], y - points[i][1]))
  const total = lengths.reduce((a, b) => a + b, 0)
  const travel = .57
  let distance = 0
  for (const [i, length] of lengths.entries()) {
    if (!length) continue
    const [x, y] = points[i], [u, v] = points[i + 1]
    const start = distance / total
    distance += length
    const end = distance / total
    const section = document.createElement('i')
    section.className = 'beamSection'
    Object.assign(section.style, { left: x + 'px', top: y + 'px', width: length + 'px',
      rotate: Math.atan2(v - y, u - x) + 'rad' })
    layer.append(section)
    // Grow from the source, then retract toward the destination. Share
    // the same clock and opacity at each bend, including a very short leg.
    const frames = [
      { opacity: 0, transform: 'scaleX(0)', offset: 0 },
      { opacity: 1, offset: .15 },
      { opacity: 1, offset: travel },
      { transform: 'scaleX(0)', offset: travel * start },
      { transform: 'scaleX(1)', offset: travel * end },
      { transform: 'translateX(0) scaleX(1)', offset: travel + (1 - travel) * start },
      { transform: 'translateX(100%) scaleX(0)', offset: travel + (1 - travel) * end },
      { opacity: 0, transform: 'translateX(100%) scaleX(0)', offset: 1 },
    ]
    moves.push(section.animate(frames.sort((a, b) => a.offset - b.offset), {
      duration: duration(ms), delay: duration(delay),
    }))
  }
  return layer
}

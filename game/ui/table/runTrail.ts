import { duration } from '../animationSpeed.ts'
import { getTrailRenderer, trailCanvas } from './trailCanvas.ts'
import { appendEffect, clearFlight } from './motionLifecycle.ts'

// Both curves have vertical end tangents. Share the control points with
// the SVG fallback so the tool, server and ice anchors always agree.
export type Curve = [sx: number, sy: number, y1: number, y2: number, tx: number, ty: number]

export function runCurve([sx, sy, y1, y2, tx, ty]: Curve) {
  return `M${sx} ${sy} C${sx} ${y1},${tx} ${y2} ${tx} ${ty}`
}

// Arc length keeps the moving tip aligned with its fading trail.
function point(data: Float32Array, index: number, x: number, y: number) {
  const j = 4 * (index + 1)
  data[j] = x
  data[j + 1] = y
  if (index) data[j + 2] = data[j - 2] + Math.hypot(x - data[j - 4], y - data[j - 3])
}

export function runTrail(curve: Curve, table: Element, ms: number, launch = 0, right?: number) {
  const renderer = getTrailRenderer()
  if (!renderer) return
  const [sx, sy, y1, y2, tx, ty] = curve
  if (Math.hypot(tx - sx, ty - sy) < 16) return
  const encounter = right === undefined
  const pad = encounter ? 16 : 32
  const left = Math.floor(Math.min(sx, tx) - pad)
  const top = Math.floor(Math.min(sy, y1, y2, ty) - pad)
  const width = Math.ceil(Math.max(sx + pad, tx + pad, (right ?? tx) + 2)) - left
  const height = Math.ceil(Math.max(sy, y1, y2, ty) + pad) - top
  const box = new DOMRect(left, top, width, height)
  // Sample once. Cumulative lengths put the moving tip at the same
  // fraction of the path as offset-distance, even on asymmetric curves.
  const count = 64
  const data = new Float32Array(4 * (count + 2))
  data[0] = Number(encounter)
  data[1] = (right ?? tx) - left
  for (let i = 0; i <= count; i++) {
    const t = i / count, u = 1 - t
    const x = sx + t * t * (3 - 2 * t) * (tx - sx) - left
    const y = u * u * (u * sy + 3 * t * y1) + t * t * (3 * u * y2 + t * ty) - top
    point(data, i, x, y)
  }
  const overlay = trailCanvas(renderer, box, data, 6 * (count + (encounter ? 2 : 4)))
  if (!overlay) return
  const { canvas } = overlay
  if (encounter) {
    canvas.classList.add('breakSignal', 'runTether')
    appendEffect(table, canvas)
  } else {
    canvas.classList.add('runOverlay', 'runUplink')
    document.body.append(canvas)
  }
  const clock = canvas.animate([{}, {}], { duration: duration(ms), delay: duration(launch) })
  overlay.follow(clock)
  return clearFlight(canvas, [clock])
}

// Both ways to stop the Runner split the same marker at the same rail
// position. The ice strike follows two edges, other sources a quadratic.
export type Strike = { x: number; y: number; near?: number }
export function stopTrail(kind: 'ice' | 'stop', x: number, y: number, delay: number, source?: Strike) {
  const renderer = getTrailRenderer()
  if (!renderer) return
  const { x: sx, y: sy, near } = source ?? { x, y, near: undefined }
  const left = Math.floor(Math.min(x - 44, sx - 8, (near ?? sx) - 8))
  const top = Math.floor(Math.min(y - 44, sy - 8))
  const width = Math.ceil(Math.max(x + 44, sx + 8, (near ?? sx) + 8)) - left
  const height = Math.ceil(Math.max(y + 44, sy + 8)) - top
  const box = new DOMRect(left, top, width, height)
  const steps = Math.hypot(x - sx, y - sy) < 1 ? 0 : near === undefined ? 32 : 2
  const data = new Float32Array(4 * (steps + 2))
  data[0] = kind === 'ice' ? 2 : 3
  if (!steps) point(data, 0, x - left, y - top)
  else if (near !== undefined) {
    point(data, 0, sx - left, sy - top)
    point(data, 1, near - left, sy - top)
    point(data, 2, x - left, y - top)
  } else {
    for (let i = 0; i <= steps; i++) {
      const t = i / steps
      point(data, i, sx + (x - sx) * t * t - left, sy + (y - sy) * t * (2 - t) - top)
    }
  }
  const overlay = trailCanvas(renderer, box, data, 6 * (steps + 4))
  if (!overlay) return
  const { canvas } = overlay
  canvas.classList.add('runOverlay', 'runOutcome')
  canvas.dataset.outcome = kind
  document.body.append(canvas)
  const clock = canvas.animate([{}, {}], { duration: duration(465), delay: duration(delay) })
  overlay.follow(clock)
  return { canvas, clock }
}

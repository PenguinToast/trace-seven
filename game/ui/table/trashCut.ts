import type { Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { midX, midY, previousFace } from './motionElements.ts'

type Spot = { x: number; y: number }

export function fx(moves: Animation[], el: Element, frames: Keyframe[], ms: number, delay = 0) {
  const move = el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' })
  moves.push(move)
  return move
}

export function part(layer: Element, name: string, x: number, y: number) {
  const el = document.createElement('div')
  el.className = name
  el.style.left = x + 'px'
  el.style.top = y + 'px'
  layer.append(el)
  return el
}

const pose = (x: number, y: number, roll: number, scale: number) =>
  `translate(${x}px, ${y}px) rotate(${roll}deg) scale(${scale})`

// Cut along a fixed fraction of the card so the light, sparks and both
// edges stay aligned on sideways ice as well as portrait cards.
const slope = -.59
const cutDelay = 72, splitTime = 94, flight = 330
const fanTime = 69
type Fan = { offset: number; roll: number; arc: number }

function cut(layer: Element, moves: Animation[], box: DOMRect, angle: number, length: number, delay: number, multiple: boolean) {
  const origin = part(layer, 'trashCut', midX(box), midY(box))
  const blade = part(origin, 'trashBlade', 0, 0)
  blade.style.width = length * 1.42 + 'px'
  blade.style.rotate = angle + 'rad'
  fx(moves, blade, [
    { opacity: 0, transform: 'translateX(-48%) scaleX(0)' }, { opacity: 1, offset: .14 },
    { opacity: 1, offset: .5, transform: 'translateX(0%) scaleX(1)' },
    { opacity: 0, transform: 'translateX(54%) scaleX(.09)' },
  ], 162, delay + 9)
  fx(moves, part(origin, 'trashBurst', -box.width * .02, 1), [
    { opacity: 0, scale: '.1' }, { opacity: 1, scale: '1', offset: .25 }, { opacity: 0, scale: '.25' },
  ], 140, delay + 43)
  for (let i = 0; i < (multiple ? 4 : 9); i++) {
    const t = (i * .381966) % 1 - .5
    const spark = part(origin, 'trashSpark', t * box.width, slope * t * box.height)
    const spread = (i % 2 ? 1 : -1) * (15 + i % 3 * 6)
    const drift = (i % 3 - 1) * 17
    spark.style.rotate = angle + (i % 3 - 1) * .7 + 'rad'
    fx(moves, spark, [
      { opacity: 0, transform: pose(0, 0, 0, .35) }, { opacity: 1, offset: .17 },
      { opacity: 0, transform: pose(spread + drift, -spread + drift, i * 5, .22) },
    ], 200 + i % 3 * 25, delay + 41 + (t + .5) * 65)
  }
}

export function sever(
  layer: Element, moves: Animation[], box: DOMRect, end: Spot, image: HTMLElement,
  side: Side, delay: number, multiple: boolean, fan?: Fan,
) {
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const distance = Math.hypot(dx, dy) || 1
  const length = Math.hypot(box.width, box.height * slope)
  const angle = Math.atan2(box.height * slope, box.width)
  const cos = Math.cos(angle), sin = Math.sin(angle)
  const bend = Math.min(multiple ? 29 : 52, Math.max(23, distance * .145))
  const open = fan ? fanTime + cutDelay : 0
  const start = delay + (fan ? 0 : cutDelay)
  const roll = fan?.roll ?? 0, offset = fan?.offset ?? 0
  if (box.width > box.height) {
    image.classList.add('sideways')
    Object.assign(image.style, { width: box.height + 'px', height: box.width + 'px', rotate: '90deg' })
  }

  for (const sign of [-1, 1]) {
    const half = part(layer, 'trashHalf ' + side, box.left, box.top)
    half.style.width = box.width + 'px'
    half.style.height = box.height + 'px'
    // Overlap the two static masks by a hair to avoid a seam before the cut.
    const edge = 50 - sign * .14
    const seam = `100% ${edge + slope * 50}%, 0 ${edge - slope * 50}%`
    half.style.clipPath = sign < 0 ? `polygon(0 0, 100% 0, ${seam})` : `polygon(${seam}, 0 100%, 100% 100%)`
    half.append(sign < 0 ? image : image.cloneNode(true))
    const rim = part(half, 'trashRim', box.width / 2, box.height / 2)
    rim.style.width = length + 3 + 'px'
    rim.style.rotate = angle + 'rad'
    fx(moves, rim, [{ opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .52 }, { opacity: 0 }], 293, delay + (fan ? fanTime : 0) + 55)

    // Split perpendicular to the blade, then bow outward without crossing.
    // Sample each arc once for both the artwork and its trailing light.
    const kick = sign * (multiple ? 11 : 14)
    const kx = -sin * kick + offset, ky = cos * kick
    const swing = sign * bend * (cos * dx + sin * dy > 0 ? -1 : 1)
    const bx = dy / distance * swing, by = -dx / distance * swing - 15 + (fan?.arc ?? 0)
    const split = open + splitTime + sign * 16
    const frames: Keyframe[] = []
    if (fan) frames.push({ offset: 0, transform: pose(0, 0, 0, .84), opacity: 0, easing: 'ease-out' })
    frames.push({ offset: open / (split + flight), transform: pose(offset, 0, roll, 1), opacity: 1, easing: 'cubic-bezier(.15,.78,.15,1)' })
    const trail = part(layer, 'trashTrail', x, y)
    trail.style.width = Math.min(74, distance * .25) + 'px'
    const light: Keyframe[] = []
    for (let i = 0; i <= 20; i++) {
      const u = i / 20, t = u * u * (2 - u), bow = 4 * t * (1 - t)
      const px = kx * (1 - t) + dx * t + bx * bow
      const py = ky * (1 - t) + dy * t + by * bow
      const tangent = Math.atan2(dy - ky + by * 4 * (1 - 2 * t), dx - kx + bx * 4 * (1 - 2 * t))
      frames.push({
        offset: (split + flight * u) / (split + flight), opacity: Math.min(1, 5 * (1 - u)),
        transform: pose(px, py, sign * (8 + 29 * t) + roll * (1 - t), 1.025 - .95 * t),
      })
      light.push({
        opacity: Math.min(1, 5 * u, 5 * (1 - u)),
        transform: `translate(${px}px, ${py}px) rotate(${tangent}rad) scaleX(${Math.sin(Math.PI * u)})`,
      })
    }
    fx(moves, half, frames, split + flight, start)
    fx(moves, trail, light, flight, start + split)
  }
  if (!fan) cut(layer, moves, box, angle, length, delay, multiple)
  // Start the landing pulse between the two halves.
  return start + open + splitTime + flight
}

// One blade crosses the entire fan. Never turn a private HQ choice or a
// newly visible card in Archives into a face on the way out of R&D.
export function shred(
  layer: Element, moves: Animation[], source: Spot, end: Spot, count: number, room: number, delay: number, arc: number,
) {
  // A single update can contain several sabotages. Keep the label exact
  // while bounding animation work, even for imported recordings.
  const n = Math.min(count, 5)
  const width = Math.min(56, room / (2.42 + Math.max(0, n - 2) * .3))
  const span = Math.min(width * .61 * (n - 1), width * 1.5)
  const box = new DOMRect(source.x - width / 2, source.y - width * .7, width, width * 1.4)
  let arrival = 0
  for (let i = 0; i < n; i++) {
    const fraction = n === 1 ? 0 : i / (n - 1) - .5
    const fan = { offset: fraction * span, roll: fraction * 18, arc: arc + fraction * 14 }
    arrival = sever(layer, moves, box, end, previousFace('corp'), 'corp', delay, true, fan)
  }
  const angle = Math.atan2(box.height * slope, width + span)
  cut(layer, moves, box, angle, Math.hypot(width + span, box.height * slope), delay + fanTime, true)
  return arrival
}

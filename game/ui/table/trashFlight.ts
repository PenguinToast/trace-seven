import type { Artwork } from '../cards/artwork.ts'
import type { Side, TrashEvent, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, boardFlash, clearOnInteraction, midX, midY, previousFace } from './motionElements.ts'
import { discardName } from './presentation.ts'
import { departureBox, pileDestination } from './pileAnchor.ts'
import './trashFlight.css'

type Spot = { x: number; y: number }

function fx(moves: Animation[], el: Element, frames: Keyframe[], ms: number, delay = 0) {
  const move = el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' })
  moves.push(move)
  return move
}

function part(layer: Element, name: string, x: number, y: number) {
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
const stagger = 28
const cutDelay = 72, splitTime = 94, flight = 330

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

function sever(
  layer: Element, moves: Animation[], box: DOMRect, end: Spot, image: HTMLElement,
  side: Side, delay: number, multiple: boolean,
) {
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const distance = Math.hypot(dx, dy) || 1
  const length = Math.hypot(box.width, box.height * slope)
  const angle = Math.atan2(box.height * slope, box.width)
  const cos = Math.cos(angle), sin = Math.sin(angle)
  const bend = Math.min(multiple ? 29 : 52, Math.max(23, distance * .145))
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
    fx(moves, rim, [{ opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .52 }, { opacity: 0 }], 293, delay + 55)

    // Split perpendicular to the blade, then bow outward without crossing.
    // Sample each arc once for both the artwork and its trailing light.
    const kick = sign * (multiple ? 11 : 14)
    const kx = -sin * kick, ky = cos * kick
    const swing = sign * bend * (cos * dx + sin * dy > 0 ? -1 : 1)
    const bx = dy / distance * swing, by = -dx / distance * swing - 15
    const split = splitTime + sign * 16
    const frames: Keyframe[] = [{ offset: 0, transform: pose(0, 0, 0, 1), opacity: 1, easing: 'cubic-bezier(.15,.78,.15,1)' }]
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
        transform: pose(px, py, sign * (8 + 29 * t), 1.025 - .95 * t),
      })
      light.push({
        opacity: Math.min(1, 5 * u, 5 * (1 - u)),
        transform: `translate(${px}px, ${py}px) rotate(${tangent}rad) scaleX(${Math.sin(Math.PI * u)})`,
      })
    }
    fx(moves, half, frames, split + flight, delay + cutDelay)
    fx(moves, trail, light, flight, delay + cutDelay + split)
  }
  cut(layer, moves, box, angle, length, delay, multiple)
  // Start the landing pulse between the two halves.
  return delay + cutDelay + splitTime + flight
}

export function animateTrash(events: TrashEvent[], before: View, after: View, positions: Map<string, DOMRect>, cardArt: Artwork) {
  const table = document.querySelector<HTMLElement>('.table')!
  return afterBoardScroll(table, () => {
    const mat = table.querySelector('.arena')!.getBoundingClientRect()
    const layer = document.createElement('div')
    layer.className = 'trashFlight'
    layer.setAttribute('aria-hidden', 'true')
    const moves: Animation[] = []
    const anchors = [table.querySelector('.arena')!]
    const shown = new Set<string>()
    let last: { arrival: number; badge: Animation } | undefined
    const old = [...before.rig, ...before.servers.flatMap(s => [...s.root, ...s.ice])]
    for (const side of new Set(events.map(e => e.side))) {
      const end = pileDestination(table, side, mat, 'discard')
      if (end.el) anchors.push(end.el)
      const batch = events.filter(e => e.side === side)
      let count = 0, arrival = 0
      for (const e of batch) {
        if (shown.size >= 3) break
        const box = departureBox(table, before.side, e, positions, mat)
        if (!box) continue
        const slot = box.left + ',' + box.top
        if (shown.has(slot)) continue
        shown.add(slot)
        const prior = old.find(f => f.uid === e.uid)
        // A facedown replacement has no ID for the Runner. A paid trash
        // during access, by contrast, can reveal the face to both players.
        const face = e.id && prior?.id === e.id ? prior : { id: e.id, uid: e.uid ?? '' }
        arrival = sever(layer, moves, box, end, previousFace(side, face, cardArt), side, count * stagger, batch.length > 1)
        count++
        // The centrals may fill the vacated slot when a remote vanishes.
        const gone = e.from && !after.servers.some(s => s.id === e.from)
        const name = gone && before.servers.find(s => s.id === e.from)?.label
        if (name) {
          const label = document.createElement('span')
          label.className = 'trashOrigin'
          label.textContent = name
          label.style.left = midX(box) + 'px'
          label.style.top = Math.max(mat.top + 12, box.top - 14) + 'px'
          layer.append(label)
          fx(moves, label, [{ opacity: 1 }, { opacity: 1, offset: .72 }, { opacity: 0 }], 410)
        }
      }
      if (arrival) fx(moves, part(layer, 'trashImpact', end.x, end.y), [
        { opacity: 0, scale: '.32' }, { opacity: .95, scale: '.49', offset: .18 }, { opacity: 0, scale: '1.28' },
      ], 233, arrival - 48)
      if (end.el) moves.push(boardFlash(end.el, { color: '#c6adff', style: 'halo', ms: 315, delay: arrival, peak: .26 }))
      const badge = document.createElement('span')
      badge.className = 'trashArrival'
      if (!end.el && side === 'runner') badge.dataset.seat = ''
      const delta = after[side].discard.length - before[side].discard.length
      badge.textContent = discardName(side) + (delta === batch.length ? ' +' + delta : '')
      badge.style.left = Math.max(55, Math.min(innerWidth - 55, end.x)) + 'px'
      const belowIcon = end.el?.matches('.node span')
      badge.style.top = (belowIcon ? end.y + 24 : end.el ? Math.max(20, end.top - 14) : end.y) + 'px'
      layer.append(badge)
      const fade = fx(moves, badge, [
        { opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, offset: .17 },
        { opacity: 1, offset: .78 }, { opacity: 0, transform: 'translateY(-2px)' },
      ], 365, arrival)
      // Both sides can lose cards together, with different flight counts.
      if (!last || arrival >= last.arrival) last = { arrival, badge: fade }
    }
    if (!last) return
    table.append(layer)
    for (const move of moves) move.id = 'boardMotion'
    return clearOnInteraction(last.badge, () => {
      layer.remove()
      for (const move of moves) move.cancel()
    }, ...anchors)
  })
}

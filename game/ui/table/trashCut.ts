import type { Side } from '../../types.ts'
import { pose, type CardFlight } from './cardFlight.ts'
import { midX, midY, previousFace } from './motionElements.ts'
import type { HandSlot } from './pileAnchor.ts'

type Spot = { x: number; y: number }

export function part(layer: Element, name: string, x: number, y: number) {
  const el = document.createElement('div')
  el.className = name
  el.style.left = x + 'px'
  el.style.top = y + 'px'
  layer.append(el)
  return el
}

// Cut along a fixed fraction of the card so the light, sparks and both
// edges stay aligned on sideways ice as well as portrait cards.
const slope = -.59
const cutDelay = 72, splitTime = 94, flight = 330
type Lift = { slot?: HandSlot; ms: number }
type Fan = Lift & { offset: number; roll: number; arc: number; origin?: Spot }

// Reuse the departing artwork. A keyed sleeve can still be in React's
// live fan, so copy just its public back in that case, never its button.
export function departingArt(slot: HandSlot) {
  const art = slot.surface.isConnected ? slot.surface.cloneNode(true) as HTMLElement : slot.surface
  art.classList.add(art.matches('img') ? 'cardart' : 'departingBack')
  return art
}

// Keep the outgoing surfaces painted while a prompt pans the board.
// The cut takes over these same positions in the frame the hold ends.
export function holdHand(slots: HandSlot[]) {
  if (!slots.length) return
  const layer = document.createElement('div')
  layer.className = 'handPickup'
  layer.setAttribute('aria-hidden', 'true')
  for (const slot of slots) {
    const mask = part(layer, 'trashLift', 0, 0)
    mask.style.clipPath = slot.clip
    const card = part(mask, 'pickupCard', midX(slot.box), midY(slot.box))
    card.style.width = slot.width + 'px'
    card.style.height = slot.strip + 'px'
    card.style.rotate = slot.angle + 'deg'
    card.append(departingArt(slot))
  }
  return layer
}

function cut({ layer, fx }: CardFlight, box: DOMRect, angle: number, length: number, delay: number, multiple: boolean) {
  const origin = part(layer, 'trashCut', midX(box), midY(box))
  const blade = part(origin, 'trashBlade', 0, 0)
  blade.style.width = length * 1.42 + 'px'
  blade.style.rotate = angle + 'rad'
  fx(blade, [
    { opacity: 0, transform: 'translateX(-48%) scaleX(0)' }, { opacity: 1, offset: .14 },
    { opacity: 1, offset: .5, transform: 'translateX(0%) scaleX(1)' },
    { opacity: 0, transform: 'translateX(54%) scaleX(.09)' },
  ], 162, delay + 9)
  fx(part(origin, 'trashBurst', -box.width * .02, 1), [
    { opacity: 0, scale: '.1' }, { opacity: 1, scale: '1', offset: .25 }, { opacity: 0, scale: '.25' },
  ], 140, delay + 43)
  for (let i = 0; i < (multiple ? 4 : 9); i++) {
    const t = (i * .381966) % 1 - .5
    const spark = part(origin, 'trashSpark', t * box.width, slope * t * box.height)
    const spread = (i % 2 ? 1 : -1) * (15 + i % 3 * 6)
    const drift = (i % 3 - 1) * 17
    spark.style.rotate = angle + (i % 3 - 1) * .7 + 'rad'
    fx(spark, [
      pose(0, 0, 0, .35, 0), { opacity: 1, offset: .17 },
      pose(spread + drift, -spread + drift, i * 5, .22, 0),
    ], 200 + i % 3 * 25, delay + 41 + (t + .5) * 65)
  }
}

export function sever(
  batch: CardFlight, box: DOMRect, end: Spot, image: HTMLElement,
  side: Side, delay: number, multiple: boolean, motion?: Fan | Lift,
) {
  const { layer, fx } = batch
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const distance = Math.hypot(dx, dy) || 1
  const length = Math.hypot(box.width, box.height * slope)
  const angle = Math.atan2(box.height * slope, box.width)
  const cos = Math.cos(angle), sin = Math.sin(angle)
  const bend = Math.min(multiple ? 29 : 52, Math.max(23, distance * .145))
  const fan = motion && 'offset' in motion ? motion : undefined
  const slot = motion?.slot
  const approach = motion?.ms ?? 0
  const open = motion ? approach + cutDelay : 0
  const start = delay + approach + cutDelay - open
  const roll = fan?.roll ?? 0, offset = fan?.offset ?? 0
  if (box.width > box.height && !image.classList.contains('choiceTile')) {
    image.classList.add('sideways')
    Object.assign(image.style, { width: box.height + 'px', height: box.width + 'px', rotate: '90deg' })
  }

  const mask = slot ? part(layer, 'trashLift', 0, 0) : layer
  if (slot) fx(mask, [{ clipPath: slot.clip }, { clipPath: 'inset(0px)' }], approach, delay)
  for (const sign of [-1, 1]) {
    const half = part(mask, 'trashHalf ' + side, box.left, box.top)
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
    fx(rim, [{ opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .52 }, { opacity: 0 }], 293, delay + approach + 55)

    // Split perpendicular to the blade, then bow outward without crossing.
    // Sample each arc once for both the artwork and its trailing light.
    const kick = sign * (multiple ? 11 : 14)
    const kx = -sin * kick + offset, ky = cos * kick
    const swing = sign * bend * (cos * dx + sin * dy > 0 ? -1 : 1)
    const bx = dy / distance * swing, by = -dx / distance * swing - 15 + (fan?.arc ?? 0)
    const split = open + splitTime + sign * 16
    const frames: Keyframe[] = []
    if (slot) {
      // Keep both halves opaque and joined until the blade arrives.
      const a = slot.angle * Math.PI / 180
      const scale = slot.box.width / (box.width * Math.cos(a) + box.height * Math.abs(Math.sin(a)))
      frames.push({
        offset: 0, ...pose(midX(slot.box) - x, midY(slot.box) - y, slot.angle, scale),
        easing: 'cubic-bezier(.18,.72,.34,1)',
      }, { offset: approach / (split + flight), ...pose(offset, 0, roll, 1) })
    } else if (fan) {
      const origin = fan.origin ?? { x, y }
      frames.push({ offset: 0, ...pose(origin.x - x, origin.y - y, 0, .2), easing: 'ease-out' })
      if (fan.origin) frames.push({ offset: approach / (split + flight), ...pose(offset, 0, roll, 1) })
    }
    frames.push({ offset: open / (split + flight), ...pose(offset, 0, roll, 1), easing: 'cubic-bezier(.15,.78,.15,1)' })
    const trail = part(layer, 'trashTrail', x, y)
    trail.style.width = Math.min(74, distance * .25) + 'px'
    const light: Keyframe[] = []
    for (let i = 0; i <= 20; i++) {
      const u = i / 20, t = u * u * (2 - u), bow = 4 * t * (1 - t)
      const px = kx * (1 - t) + dx * t + bx * bow
      const py = ky * (1 - t) + dy * t + by * bow
      const tangent = Math.atan2(dy - ky + by * 4 * (1 - 2 * t), dx - kx + bx * 4 * (1 - 2 * t))
      frames.push({
        offset: (split + flight * u) / (split + flight),
        ...pose(px, py, sign * (8 + 29 * t) + roll * (1 - t), 1.025 - .95 * t, Math.min(1, 5 * (1 - u))),
      })
      light.push({
        opacity: Math.min(1, 5 * u, 5 * (1 - u)),
        transform: `translate(${px}px, ${py}px) rotate(${tangent}rad) scaleX(${Math.sin(Math.PI * u)})`,
      })
    }
    fx(half, frames, split + flight, start)
    fx(trail, light, flight, start + split)
  }
  if (!fan) cut(batch, box, angle, length, delay + approach, multiple)
  // Start the landing pulse between the two halves.
  return start + open + splitTime + flight
}

// One blade crosses the entire fan. Never turn a private HQ choice or a
// newly visible card in Archives into a face on the way out of R&D.
export function shred(
  batch: CardFlight, source: Spot, end: Spot, count: number, room: number, delay: number, arc: number,
  side: Side = 'corp', raised?: Spot, sleeves: HandSlot[] = [],
) {
  // A single update can contain several sabotages. Keep the label exact
  // while bounding animation work, even for imported recordings.
  const n = Math.min(count, 5)
  const width = Math.min(56, room / (2.42 + Math.max(0, n - 2) * .3))
  const span = Math.min(width * .61 * (n - 1), width * 1.5)
  const at = raised ?? source, origin = raised && source
  const ms = raised || sleeves.length ? 145 : 69
  const box = new DOMRect(at.x - width / 2, at.y - width * .7, width, width * 1.4)
  let arrival = 0
  for (let i = 0; i < n; i++) {
    const fraction = n === 1 ? 0 : i / (n - 1) - .5
    const slot = sleeves[i]
    const fan = { offset: fraction * span, roll: fraction * 18, arc: arc + fraction * 14, origin, slot, ms }
    arrival = sever(batch, box, end, slot ? departingArt(slot) : previousFace(side), side, delay, true, fan)
  }
  const angle = Math.atan2(box.height * slope, width + span)
  cut(batch, box, angle, Math.hypot(width + span, box.height * slope), delay + ms, true)
  return arrival
}

import { type Message } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Side, View } from '../../types.ts'
import { rival } from '../../protocol.ts'
import { settledCenter } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { planSleeves } from './sleeveMotion.ts'
import type { PileZone } from './piles.ts'

type Source = { side: Side; uid?: string; zone?: string; from?: string }

function centralFor(zone?: string) {
  return zone === 'discard' ? 'archives' : zone === 'hand' ? 'hq' : zone === 'deck' ? 'rd' : undefined
}

export function opponentAnchor(table: Element, side: Side) {
  const fan = table.querySelector('.opponentHand[data-side="' + side + '"]')
  const el = fan?.querySelector('.opponentFan') ?? fan
  const box = visibleBox(el)
  if (el && box) return { el, box }
}

// A row and its surviving cards may both be gliding. Save the destination
// of each slot for the next move, not the first frame of either animation.
function settledBox(el: Element, box: DOMRect) {
  const { x, y } = settledCenter(el, box)
  return new DOMRect(x - box.width / 2, y - box.height / 2, box.width, box.height)
}

const fanKey = (side: Side) => 'opponent-hand/' + side
// A bounding box includes rotation and only the clickable part of an
// edge card. Keep the printed width and tilt with that frame's position.
export type HandSlot = ReturnType<typeof handPose> & { box: DOMRect; surface: HTMLElement; clip: string; back: boolean }
const fanPose = new WeakMap<DOMRect, HandSlot>()
const sleeves = new WeakMap<DOMRect, HandSlot[]>()

// Hover, focus and selection can level a card partway through a tilt.
// Read the painted angle instead of the fan's resting angle.
export function handPose(card: HTMLElement) {
  const style = getComputedStyle(card.closest('.cardWrap') ?? card)
  const scale = parseFloat(style.scale) || 1
  const matrix = new DOMMatrix(style.transform === 'none' ? undefined : style.transform)
  const angle = Math.atan2(matrix.b, matrix.a) * 180 / Math.PI
  return { angle, width: card.offsetWidth * scale, strip: card.offsetHeight * scale }
}

// A new prompt can shorten the mat enough to hide a previously visible
// hand. Decide visibility in the frame the card actually leaves.
export function previousHandSlot(positions: Map<string, DOMRect>, uid: string) {
  const box = positions.get(uid)
  return box && fanPose.get(box)
}

// Called only for a confirmed loss of the focused HQ face. The button
// stays in the fan while its foreground printing moves and may enlarge.
export function departingPulse(positions: Map<string, DOMRect>, uid: string) {
  const card = document.querySelector<HTMLElement>('.hqPulseCard[data-access-uid="' + CSS.escape(uid) + '"]')
  if (!card) return
  const style = getComputedStyle(card)
  const scale = parseFloat(style.scale) || 1
  const box = card.getBoundingClientRect()
  const slot: HandSlot = {
    box, angle: parseFloat(style.rotate), width: parseFloat(style.width) * scale,
    strip: parseFloat(style.height) * scale, clip: 'inset(0px)', back: false, surface: card.querySelector('img')!,
  }
  positions.set(uid, box)
  fanPose.set(box, slot)
  return slot
}

// Reserve each departing back once. The old rectangle belongs to this
// revision only, so simultaneous plays, costs and draws share one plan.
export function prepareSleeves(positions: Map<string, DOMRect>, side: Side,
  before: number, after: number, draws: number, returns: number, key: string) {
  const fan = positions.get(fanKey(side))
  const backs = fan && sleeves.get(fan)
  const plan = planSleeves(backs?.length ?? 0, before, after, draws, returns, key)
  if (fan && backs) sleeves.set(fan, plan.leaving.map(i => backs[i]))
  return plan
}

export function takeHandSlot(positions: Map<string, DOMRect>, side: Side, uid?: string) {
  const fan = positions.get(fanKey(side))
  const backs = fan && sleeves.get(fan)
  return backs ? backs.shift() : uid ? previousHandSlot(positions, uid) : undefined
}

export function departingSleeves(positions: Map<string, DOMRect>, side: Side, lost: number) {
  const fan = positions.get(fanKey(side))
  return (fan && sleeves.get(fan)?.splice(0, Math.min(5, lost))) ?? []
}

export function arrivingBacks(table: Element, side: Side, kind: 'draw' | 'transfer' = 'transfer') {
  const fan = opponentAnchor(table, side)
  return fan ? [...fan.el.querySelectorAll<HTMLElement>('.fanBack[data-arrived="' + kind + '"]')] : []
}

function rememberSlot(card: HTMLElement, box: DOMRect, top: number, bottom: number): HandSlot {
  const surface = card.querySelector<HTMLElement>('img, .cardback')!
  const clip = `inset(${Math.max(0, top)}px 0 ${Math.max(0, innerHeight - bottom)}px)`
  return { box, surface, clip, back: surface.matches('.cardback'), ...handPose(card) }
}

export function rememberHands(table: Element, view: View, positions: Map<string, DOMRect>) {
  // A scrolling mat can recenter the lower hand as rows enter and leave.
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  for (const card of table.querySelectorAll<HTMLElement>('.hand [data-uid]')) {
    const slot = settledBox(card, card.getBoundingClientRect())
    positions.set(card.dataset.uid!, slot)
    // The lower fan can show only the title strips above a decision panel.
    if (slot.width && midX(slot) >= mat.left && midX(slot) < mat.right &&
        slot.bottom > mat.top && slot.top + 12 < mat.bottom)
      fanPose.set(slot, rememberSlot(card, slot, mat.top, mat.bottom))
  }

  // Only a projected, visible face gets an individual origin. Preserve a
  // single anonymous origin even when the final sleeve leaves the board.
  const side = rival(view.side)
  positions.delete(fanKey(side))
  for (const face of view[side].hand) if (face.id) positions.delete(face.uid)
  const fan = opponentAnchor(table, side)
  if (!fan) return
  const origin = settledBox(fan.el, fan.box)
  positions.set(fanKey(side), origin)
  const top = table.hasAttribute('data-hand-grid') ? 0 : mat.top
  if (fan.el.matches('.opponentFan')) {
    // The final +N tile participates in the glide but has no back to lift.
    const backs = [...fan.el.querySelectorAll<HTMLElement>(':scope > .fanBack')].map(back =>
      rememberSlot(back, settledBox(back, back.getBoundingClientRect()),
        Math.max(top, origin.top), Math.min(mat.bottom, origin.bottom)))
    sleeves.set(origin, backs)
    return
  }
  for (const button of fan.el.querySelectorAll<HTMLElement>('[data-opponent-uid]')) {
    const box = visibleBox(button)
    if (!box) continue
    const slot = settledBox(button, box)
    positions.set(button.dataset.opponentUid!, slot)
    fanPose.set(slot, rememberSlot(button, slot, top, mat.bottom))
  }
}

export function handOrigin(positions: Map<string, DOMRect>, side: Side, uid?: string) {
  const card = uid && positions.get(uid)
  if (card) return card
  const fan = positions.get(fanKey(side))
  if (fan) return smallCard(fan)
}

export function pileAnchor(table: Element, side: Side, zone?: string, from?: string) {
  if (zone === 'hand' && !from) {
    const hand = opponentAnchor(table, side)
    if (hand) return hand
  }
  const seat = table.querySelector('.pilot.' + side)!
  const central = centralFor(zone)
  const site = from ? table.querySelector('[data-site="' + CSS.escape(from) + '"]')
    : side === 'corp' && central ? table.querySelector('[data-central="' + central + '"]') : undefined
  const selector = zone === 'discard' ? '[data-discard]' : zone === 'score' ? '.track' :
    zone === 'hand' ? '.seatHand, [data-pile=hand]' : zone ? '[data-pile="' + CSS.escape(zone) + '"]' : undefined
  for (const el of [site?.querySelector('.node span'), site?.querySelector('.sitename'),
    ...(selector ? seat.querySelectorAll(selector) : [])]) {
    const box = visibleBox(el)
    if (el && box) return { el, box }
  }
}

export function pileDestination(table: Element, side: Side, mat: DOMRect, zone: PileZone | 'removed') {
  const target = pileAnchor(table, side, zone)
  if (target) {
    const { x, y } = settledCenter(target.el, target.box)
    return { el: target.el, x, y, top: y - target.box.height / 2 }
  }
  // Folded Runner piles belong to the Runner's seat. A label in the
  // arena can land on top of a Corp central on a narrow board.
  if (side === 'runner' && zone !== 'removed') {
    const seat = table.querySelector('.pilot.runner')!.getBoundingClientRect()
    return { el: undefined, x: seat.right - 49, y: seat.bottom - 2, top: seat.bottom }
  }
  // Compact seats fold their piles away. Aim the transient label toward
  // the scrolled-away central or underneath the appropriate seat.
  const central = centralFor(zone)
  const near = (central && table.querySelector('[data-central="' + central + '"]')) ?? table.querySelector('.pilot.' + side)!
  const x = Math.max(mat.left + 54, Math.min(mat.right - 54, midX(near.getBoundingClientRect())))
  return { el: undefined, x, y: mat.top + 18, top: mat.top }
}

// Keep the destination readable even when a compact seat folds its piles away.
export function pileCaption(layer: HTMLElement, end: ReturnType<typeof pileDestination>, title: Message) {
  const badge = document.createElement('span')
  badge.className = 'playArrival'
  badge.textContent = motionText(title)
  const y = !end.el ? end.y : end.el.matches('.node span') ? end.y + 24 :
    end.el.matches('.seatHand') ? end.el.closest('.pilot')!.getBoundingClientRect().bottom :
    end.y < innerHeight * .5 ? end.el.getBoundingClientRect().bottom + 14 : end.top - 14
  layer.append(badge)
  // A card can resolve into the Heap while another enters the grip.
  // Reserve each label's resting place once, including delayed arrivals.
  const half = badge.offsetWidth / 2 + 3
  const x = Math.max(half, Math.min(innerWidth - half, end.x))
  const gap = badge.offsetHeight + 5
  let top = Math.max(gap / 2, Math.min(innerHeight - gap / 2, y))
  const roomAbove = top >= gap * 3
  const direction = roomAbove && (top < innerHeight / 2 || top > innerHeight - gap * 3) ? -1 : 1
  const rows = [...layer.closest('.table')!.querySelectorAll<HTMLElement>('.playArrival')]
    .filter(el => el !== badge && Math.abs(parseFloat(el.style.left) - x) < half + el.offsetWidth / 2)
    .map(el => parseFloat(el.style.top)).sort((a, b) => direction * (a - b))
  for (const row of rows) if (Math.abs(row - top) < gap) top = row + direction * gap
  badge.style.left = x + 'px'
  badge.style.top = top + 'px'
  return badge
}

export function smallCard(box: DOMRect) {
  const h = Math.min(160, Math.max(78, box.height))
  return new DOMRect(midX(box) - h * 5 / 14, midY(box) - h / 2, h * 5 / 7, h)
}

export function departureBox(table: Element, viewer: Side, e: Source, positions: Map<string, DOMRect>, mat: DOMRect) {
  if (e.zone === 'hand' && viewer !== e.side) {
    const hand = handOrigin(positions, e.side, e.uid)
    if (hand) return hand
  }
  const old = e.uid && positions.get(e.uid)
  if (old && midX(old) >= mat.left && midX(old) < mat.right && midY(old) >= mat.top && midY(old) < mat.bottom)
    return old
  const origin = pileAnchor(table, e.side, e.zone, e.from)
  if (origin) return smallCard(origin.box)
}

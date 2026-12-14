import { type Message } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Side, View } from '../../types.ts'
import { rival } from '../../protocol.ts'
import { settledCenter } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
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
export function rememberHands(table: Element, view: View, positions: Map<string, DOMRect>) {
  // A scrolling mat can recenter the lower hand as rows enter and leave.
  for (const card of table.querySelectorAll<HTMLElement>('.hand [data-uid]'))
    positions.set(card.dataset.uid!, settledBox(card, card.getBoundingClientRect()))

  // Only a projected, visible face gets an individual origin. Preserve a
  // single anonymous origin even when the final sleeve leaves the board.
  const side = rival(view.side)
  positions.delete(fanKey(side))
  for (const face of view[side].hand) if (face.id) positions.delete(face.uid)
  const fan = opponentAnchor(table, side)
  if (!fan) return
  positions.set(fanKey(side), settledBox(fan.el, fan.box))
  for (const button of fan.el.querySelectorAll<HTMLElement>('[data-opponent-uid]')) {
    const box = visibleBox(button)
    if (box) positions.set(button.dataset.opponentUid!, settledBox(button, box))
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

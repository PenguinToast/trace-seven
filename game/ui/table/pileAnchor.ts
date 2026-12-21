import { msg, type Message } from '../../engine/messages.ts'
import type { Side } from '../../types.ts'
import type { PileZone } from './piles.ts'
import { motionText } from './motionText.ts'
import { settledCenter } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { smallCard } from './cardPose.ts'
import { handOrigin, opponentAnchor } from './handOrigins.ts'
import { inHostFan } from './fanOrigins.ts'

type Source = { side: Side; uid?: string; zone?: string; from?: string }

// On a shallow mat, borrow space above it. Keep the decision and its
// buttons beside or below the mat completely outside the receipt.
export function receiptArea(mat: DOMRect, height = 152) {
  if (mat.height >= height) return mat
  const top = Math.max(3, mat.bottom - height)
  return new DOMRect(mat.x, top, mat.width, mat.bottom - top)
}

export function pilePath(parent: Element, from: 'HQ' | 'Grip' | 'R&D',
  { suffix = '', showOrigin = true }: { suffix?: string; showOrigin?: boolean } = {}) {
  const path = document.createElement('span')
  path.className = 'pilePath'
  if (showOrigin) path.append(motionText(msg(from)))
  path.append(document.createElement('span'),
    motionText(msg(from === 'Grip' ? 'Heap' : 'Archives')) + suffix)
  parent.append(path)
}

function centralFor(zone?: string) {
  return zone === 'discard' ? 'archives' : zone === 'hand' ? 'hq' : zone === 'deck' ? 'rd' : undefined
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

export function departureBox(table: Element, viewer: Side, e: Source, positions: Map<string, DOMRect>, mat: DOMRect) {
  if (e.zone === 'hand' && viewer !== e.side) {
    const hand = handOrigin(positions, e.side, e.uid)
    if (hand) return hand
  }
  const old = e.uid && positions.get(e.uid)
  if (old && inHostFan(old)) return old
  if (old && midX(old) >= mat.left && midX(old) < mat.right && midY(old) >= mat.top && midY(old) < mat.bottom)
    return old
  const origin = pileAnchor(table, e.side, e.zone, e.from)
  if (origin) return smallCard(origin.box)
}

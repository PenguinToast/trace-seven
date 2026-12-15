import { msg } from '../../engine/messages.ts'
import type { View } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import { cardFlight, pose } from './cardFlight.ts'
import type { Redraw } from './drawFeedback.ts'
import { animateDraw, redrawBacks, sleeveSlot } from './drawMotion.ts'
import { midX, midY, previousFace, svgNS, trace } from './motionElements.ts'
import { finishDeparture, groupFlights } from './motionLifecycle.ts'
import { handOrigin, previousHandSlot } from './handOrigins.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName } from './piles.ts'
import './foldMotion.css'

const dealAt = 525, stagger = 40

// Start on the outgoing hand's last painted frame. The deal can wait for
// the board to settle, but waiting to lift these cards leaves an empty hand.
export function animateRedraw(draw: Redraw, before: View, positions: Map<string, DOMRect>, art: Artwork) {
  const table = document.querySelector<HTMLElement>('.table')!
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const { side, returned } = draw
  const deck = pileDestination(table, side, mat, 'deck')
  const hand = pileDestination(table, side, mat, 'hand')
  const n = Math.min(5, draw.count)
  const far = side !== before.side
  // An opponent's private fan only supplies decorative sleeves. They have
  // no handles and never stand in for a particular card in the deck.
  const kept = Math.max(0, before[side].hand.length - draw.count)
  const backs = !draw.cards.size && far ? redrawBacks(hand.el, kept) : undefined
  // A bundled mandatory draw can already have a sixth sleeve on the mat.
  for (const back of backs ?? []) back.dataset.arrived = ''
  const prior = backs?.length && handOrigin(positions, side)
  const shift = prior ? midY(prior) - hand.y : 0
  const slots = Array.from({ length: n }, (_, i) => {
    const back = backs?.[i]
    if (back) {
      const { box, angle } = sleeveSlot(back)
      box.y += shift
      return { box, angle, width: back.offsetWidth, face: undefined }
    }
    const face = returned[i]
    const slot = face && previousHandSlot(positions, face.uid)
    if (slot) return { ...slot, face }
  })
  const visible = slots.flatMap(s => s ? [s.box] : [])
  const size = slots.find(slot => slot)?.width ?? 46
  const x = visible.length ? (midX(visible[0]) + midX(visible.at(-1)!)) / 2 : hand.x
  const middle = visible.length ? midY(visible[0]) : hand.y
  const y = Math.max(size * .7, Math.min(mat.bottom - size * .7, middle + size * (far ? .62 : -.5)))
  const width = Math.max(36, Math.min(size, 66, mat.height * .31))
  const { layer, moves, fx } = cardFlight('foldFlight ' + side)
  layer.style.setProperty('--fold-size', size + 'px')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  if (backs?.length) {
    // Let the full sleeve emerge as the packet leaves the clipped row.
    layer.dataset.backs = ''
    fx(layer, [{ clipPath: 'inset(' + (hand.top + shift) + 'px 0 0)' }, { clipPath: 'inset(0px)' }], 162)
  }
  const bend = Math.min(35, Math.abs(deck.x - x) * .12)
  const viaX = (x + deck.x) / 2, viaY = (y + deck.y) / 2 - bend
  trace(svg, moves, `M${x} ${y} Q${viaX} ${viaY - bend} ${deck.x} ${deck.y}`, 175, 215)
  for (const [i, slot] of slots.entries()) {
    const piece = document.createElement('div')
    piece.className = 'foldCard'
    layer.append(piece)
    const rank = i - (n - 1) / 2
    const sleeve = previousFace(side)
    const lag = i * 14
    if (slot?.face) {
      const front = previousFace(side, slot.face, art)
      piece.append(front)
      fx(front, [{ rotate: 'y 0deg', easing: 'ease-in' }, { rotate: 'y 90deg' }], 72, lag + 28)
      fx(sleeve, [{ rotate: 'y -90deg', easing: 'ease-out' }, { rotate: 'y 0deg' }], 72, lag + 100)
    }
    piece.append(sleeve)
    const origin = slot ? pose(midX(slot.box), midY(slot.box), slot.angle, 1)
      : pose(visible.length ? x : hand.x, visible.length ? y : hand.y, rank * 4, .28, 0)
    // The outer cards sweep inward, then alternate sides of a short
    // riffle at the deck. Deal in the opposite direction from the stack.
    const split = i % 2 ? -1 : 1
    const stack = pose(deck.x + rank, deck.y - rank * 1.6, rank * 2, width / size)
    const leave = dealAt + i * stagger
    const time = leave + 55
    fx(piece, [
      origin,
      { ...origin, offset: lag / time, easing: 'cubic-bezier(.28,.65,.3,1)' },
      { ...pose(x + rank * size * .09, y + rank * rank, rank * 6, .85), offset: (172 + lag) / time, easing: 'ease-in' },
      { ...pose(viaX + rank * 3, viaY, rank * 3 - 9, .64), offset: 292 / time, easing: 'ease-out' },
      { ...stack, offset: 370 / time, easing: 'ease-out' },
      { ...pose(deck.x + split * width * .48, deck.y - rank * 2, split * 13, width / size), offset: 432 / time, easing: 'ease-in-out' },
      { ...stack, offset: (490 + i * 8) / time },
      { ...stack, offset: leave / time, easing: 'ease-in-out' },
      { ...stack, opacity: 0 },
    ], time)
  }
  const ring = document.createElement('i')
  ring.className = 'foldRing'
  ring.style.left = deck.x + 'px'
  ring.style.top = deck.y + 'px'
  layer.append(ring)
  fx(ring, [{ opacity: 0, scale: .25 }, { opacity: 1, offset: .27 }, { opacity: 0, scale: 1.45 }], 202, 434)
  table.append(layer)
  if (!deck.el) {
    const caption = pileCaption(layer, deck, msg(pileName(side, 'deck')))
    fx(caption, [{ opacity: 0 }, { opacity: 1, offset: .29 }, { opacity: 1, offset: .65 }, { opacity: 0 }], 385, 247)
  }
  // Dismissing the decision panel clamps the hand scroll on compact
  // boards. The old hand is already flying in screen coordinates.
  const stopFold = finishDeparture(layer, moves, table)
  const stopDeal = animateDraw(draw, art, dealAt, { ...deck, width, stagger, kept })
  return groupFlights([stopFold, stopDeal])
}

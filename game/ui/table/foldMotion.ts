import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { handAngle, type Redraw } from './drawFeedback.ts'
import { animateDraw } from './drawMotion.ts'
import { clearFlight, midX, midY, previousFace, svgNS, trace } from './motionElements.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName } from './piles.ts'
import './foldMotion.css'

const pose = (x: number, y: number, angle: number, scale: number, opacity = 1) => ({
  transform: `translate(${x}px, ${y}px) rotate(${angle}deg) scale(${scale})`, opacity,
})

// Start on the outgoing hand's last painted frame. The deal can wait for
// the board to settle, but waiting to lift these cards leaves an empty hand.
export function animateRedraw(draw: Redraw, before: View, positions: Map<string, DOMRect>, art: Artwork) {
  const table = document.querySelector<HTMLElement>('.table')!
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const { side, returned } = draw
  const deck = pileDestination(table, side, mat, 'deck')
  const hand = pileDestination(table, side, mat, 'hand')
  const n = Math.min(5, draw.count)
  const slots = returned.map(f => positions.get(f.uid))
  const visible = slots.filter((r): r is DOMRect => !!r && r.width > 0 &&
    midX(r) >= mat.left && midX(r) < mat.right && r.bottom > mat.top && r.top < mat.bottom)
  const size = visible.length ? table.querySelector<HTMLElement>('.hand .face')?.offsetWidth || 80 : 46
  const x = visible.length ? (midX(visible[0]) + midX(visible.at(-1)!)) / 2 : hand.x
  const y = visible.length ? Math.min(midY(visible[0]) - size * .42, mat.bottom - size * .85)
    : hand.y + (hand.y < innerHeight / 2 ? 1 : -1) * size * .75
  const layer = document.createElement('div')
  layer.className = 'foldFlight ' + side
  layer.setAttribute('aria-hidden', 'true')
  layer.style.setProperty('--fold-size', size + 'px')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  table.append(layer)
  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0) {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' }))
  }

  const bend = Math.min(35, Math.abs(deck.x - x) * .12)
  const viaX = (x + deck.x) / 2, viaY = (y + deck.y) / 2 - bend
  trace(svg, moves, `M${x} ${y} Q${viaX} ${viaY - bend} ${deck.x} ${deck.y}`, 79, 184)
  const cards = before[side].hand
  for (let i = 0; i < n; i++) {
    const piece = document.createElement('div')
    piece.className = 'foldCard'
    layer.append(piece)
    const rank = i - (n - 1) / 2
    const sleeve = previousFace(side)
    const start = slots[i], face = returned[i]
    const shown = start && visible.includes(start)
    if (shown) {
      const front = previousFace(side, face, art)
      piece.append(front)
      fx(front, [{ rotate: 'y 0deg', easing: 'ease-in' }, { rotate: 'y 90deg' }], 46, 59 + i * 5)
      fx(sleeve, [{ rotate: 'y -90deg', easing: 'ease-out' }, { rotate: 'y 0deg' }], 46, 105 + i * 5)
    } else if (visible.length) {
      // Cards outside the scrolled hand join after the visible ones turn.
      fx(sleeve, [{ opacity: 0 }, { opacity: 1 }], 41, 116)
    }
    piece.append(sleeve)
    const origin = shown ? pose(midX(start), midY(start), handAngle(cards.indexOf(face), cards.length), 1)
      : pose(visible.length ? x : hand.x, visible.length ? y : hand.y, rank * 4, .28, 0)
    const gather = pose(x + rank * size * .095, y + rank * rank * 1.6, rank * 8, .91)
    const end = pose(deck.x, deck.y, -6, Math.min(.46, 27 / size), 0)
    fx(piece, [
      { ...origin, easing: 'cubic-bezier(.16,.69,.33,1)' },
      { ...gather, offset: .38, easing: 'ease-in' },
      { ...pose(viaX + rank * 4, viaY, rank * 4 - 11, .68), offset: .69, easing: 'ease-out' },
      end,
    ], 237)
    // Keep a hidden redraw close to its two piles, clear of the player's
    // own hand and the mandatory draw. No hidden slot supplies an origin.
    if (!draw.cards.size) {
      const back = previousFace(side)
      back.classList.add('foldPacket')
      layer.append(back)
      fx(back, [end, { ...gather, offset: .53 }, { ...gather, offset: .69 }, origin], 314, 240)
    }
  }
  const ring = document.createElement('i')
  ring.className = 'foldRing'
  ring.style.left = deck.x + 'px'
  ring.style.top = deck.y + 'px'
  layer.append(ring)
  fx(ring, [{ opacity: 0, scale: .25 }, { opacity: 1, offset: .27 }, { opacity: 0, scale: 1.45 }], 202, 164)
  if (!deck.el) {
    const caption = pileCaption(layer, deck, pileName(side, 'deck'))
    fx(caption, [{ opacity: 0 }, { opacity: 1, offset: .29 }, { opacity: 1, offset: .65 }, { opacity: 0 }], 323, 90)
  }
  // Dismissing the decision panel clamps the hand scroll on compact
  // boards. The old hand is already flying in screen coordinates.
  const stopFold = clearFlight(layer, moves, table)
  const stopDeal = draw.cards.size ? animateDraw(draw, art, 235, deck) : undefined
  return () => { stopFold(); stopDeal?.() }
}

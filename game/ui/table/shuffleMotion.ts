import { joinMessages, msg } from '../../engine/messages.ts'
import type { ShuffleEvent, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight, pose, type CardFlight } from './cardFlight.ts'
import { departingArt, holdHand, liftHand } from './handPickup.ts'
import { boardFlash, midX, midY, previousFace } from './motionElements.ts'
import { afterBoardScroll, finishDeparture } from './motionLifecycle.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { takeHandSlot, type HandSlot } from './handOrigins.ts'
import { pileName } from './piles.ts'
import type { ZoneMove } from './zoneMoves.ts'
import './shuffleMotion.css'

// A hand shuffle names the pile and count, never the chosen copies.
// Use visible handles only if this one shuffle explains every departure.
function shuffledHand(event: ShuffleEvent, before: View, after: View, positions: Map<string, DOMRect>) {
  const { side, from, count } = event
  if (from !== 'hand' || !count) return []
  const gone = before[side].hand.filter(f => f.id && !after[side].hand.some(c => c.uid === f.uid))
  if (gone.length && gone.length !== count) return []
  return Array.from({ length: Math.min(3, count) }, (_, i) => takeHandSlot(positions, side, gone[i]?.uid))
    .filter((slot): slot is HandSlot => !!slot)
}

function riffleCard(batch: CardFlight, slot: HandSlot, event: ShuffleEvent, delay: number) {
  const card = document.createElement('div')
  card.className = 'riffleCard ' + event.side
  liftHand(batch, slot, delay).append(card)
  const image = departingArt(slot)
  card.append(image)
  if (!slot.back) {
    const back = previousFace(event.side)
    card.append(back)
    batch.fx(image, [{ rotate: 'y 0deg' }, { rotate: 'y 90deg' }], 76, delay + 65, 'ease-in')
    batch.fx(back, [{ rotate: 'y -90deg' }, { rotate: 'y 0deg' }], 76, delay + 141, 'ease-out')
  }
  return card
}

// Keep the two halves in alternating paint order. Only the incoming half
// leaves the source. A search or a private origin cuts the deck in place.
function riffle(batch: CardFlight, table: Element, mat: DOMRect, event: ShuffleEvent, transfers: ZoneMove[], slots: HandSlot[], gather: number) {
  const { layer, moves, fx } = batch
  const { side, from, count } = event
  const delay = Math.max(gather, transfers.some(e => e.destination === 'deck') ? 360 : 0)
  const deck = pileDestination(table, side, mat, 'deck')
  const pile = from && count ? pileDestination(table, side, mat, from) : undefined
  const incoming = slots.length || pile?.el && Math.hypot(pile.x - deck.x, pile.y - deck.y) > 36 ? pile : undefined
  const central = deck.el?.matches('.node span') ? deck.el : undefined
  const size = central ? Math.min(54, central.getBoundingClientRect().width * .94) : 32
  const x = Math.max(size, Math.min(innerWidth - size, deck.x)), y = deck.y
  const dir = incoming && incoming.x > x ? -1 : 1
  // A folded stack sits at the bottom edge of the Runner's panel. Keep
  // its fan inside that seat, clear of the Corp centrals just below.
  const rise = (y < size * 2.7 || deck.el && !central && y < innerHeight / 2 ? 1 : -1) * size
  const span = incoming ? 624 : 454
  const n = incoming ? Math.min(3, count!) : 2
  for (let k = 0; k < 2 * n + 1; k++) {
    const half = k % 2 ? -1 : 1
    const rank = (k - n) * 2 / n
    const shift = half * dir
    const slot = half < 0 ? slots[(k - 1) / 2] : undefined
    // Keep the original print and border at their native size on pickup.
    const width = slot?.width ?? size
    const target = size / width
    const fan = pose(x + rank * dir * size * .12, y + rise * .67 + rank * 2, rank * dir * 6, .98 * target)
    const square = pose(x, y + rise * .23, 0, .91 * target)
    const settle = pose(deck.x, y, 0, .4 * target, 0)
    let wait = 0
    let frames: Keyframe[]
    if (incoming && half < 0) {
      const j = (k - 1) / 2
      wait = j * 65
      const sx = slot ? midX(slot.box) : incoming.x, sy = slot ? midY(slot.box) : incoming.y
      const dx = x - sx + shift * size * (.23 + .14 * j)
      const dy = y + rise * .76 - sy
      const arc = (slot ? sy < innerHeight / 2 ? size : -size : rise) * (.89 + .18 * j)
      const scale = slot ? 1 : .29
      frames = Array.from({ length: 25 }, (_, i) => {
        const t = i / 24, s = t * t * (3 - 2 * t), bow = 4 * t * (1 - t)
        return {
          ...pose(sx + dx * s, sy + dy * s + arc * bow,
            (slot?.angle ?? 0) * (1 - s) + shift * ((16 - 6 * j) * s + (14 - 6 * j) * bow),
            scale * (1 - s) + .93 * target * s + (slot ? .05 : .31) * bow, slot ? 1 : Math.min(1, t * 5)),
          offset: .62 * t,
        }
      })
      frames.push({ ...fan, offset: .77 }, { ...square, offset: .9 }, settle)
    } else {
      wait = incoming ? 89 : 0
      frames = [
        pose(deck.x, y, 0, .38, 0),
        { ...pose(x + shift * size * .2, y + rise * .4, shift * 9, .83), offset: .21 },
        { ...pose(x + size * (shift * .36 + rank * dir * .1), y + rise * .76 + rank * 3, shift * 10 + rank * dir * 5, .93), offset: .51 },
        { ...fan, offset: .73 }, { ...square, offset: .89 }, settle,
      ]
    }
    const card = slot ? riffleCard(batch, slot, event, delay + wait) : previousFace(side)
    if (!slot) layer.append(card)
    card.style.width = width + 'px'
    fx(card, frames, span - wait, delay + wait, incoming && half < 0 ? 'linear' : 'ease-in-out')
  }
  const arrival = delay + span - 98
  if (deck.el) moves.push(boardFlash(deck.el, { color: '#a6e8ff', style: 'halo', ms: 295, delay: arrival, peak: .3 }))
  const namedDeck = transfers.some(e => e.from === 'deck' || e.destination === 'deck')
  if (count ? !central || count > n : !central && !namedDeck) {
    const pile = msg(pileName(side, 'deck'))
    const title = count ? msg('{0} +{1}', pile, count) : joinMessages([pile, msg('Shuffle')])
    const label = pileCaption(layer, deck, title)
    moves.push(label.animate([{ opacity: 0 }, { opacity: 1, offset: .16 }, { opacity: 1, offset: .73 }, { opacity: 0 }],
      { delay: duration(arrival), duration: duration(417) }))
  }
}

export function animateShuffle(events: ShuffleEvent[], transfers: ZoneMove[], before: View, after: View,
  positions: Map<string, DOMRect>, gather = 0) {
  const table = document.querySelector<HTMLElement>('.table')!
  const arena = table.querySelector<HTMLElement>('.arena')!
  // One shuffle per deck even when a replay advances several steps.
  const shuffles = [...new Map(events.map(e => [e.side, e])).values()].map(event => ({
    event, slots: events.some(e => e !== event && e.side === event.side) ? [] : shuffledHand(event, before, after, positions),
  }))
  return afterBoardScroll(table, () => {
    const mat = arena.getBoundingClientRect()
    const flight = cardFlight('riffle')
    table.append(flight.layer)
    for (const { event, slots } of shuffles) {
      riffle(flight, table, mat, event, transfers.filter(e => e.side === event.side), slots, event.side === 'corp' ? gather : 0)
    }
    return finishDeparture(flight.layer, flight.moves)
  }, { hold: holdHand(shuffles.flatMap(item => item.slots)) })
}

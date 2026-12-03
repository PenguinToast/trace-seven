import type { Face, Side, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import type { Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import { cardLocations } from './choiceLabels.ts'
import { settledCenter } from './glide.ts'
import { afterBoardScroll, boardFlash, clearFlight, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName } from './piles.ts'
import { flashReveals } from './revealMotion.ts'
import type { RevealedCard, ZoneMove } from './zoneMoves.ts'
import './zoneMotion.css'

const flight = 437
type Landing = { x: number; y: number; slot?: HTMLElement }

// Lift free of the row, turn sideways ice upright, then settle at the
// receiving card's actual angle. Keep the same curve at every play speed.
function recallPath(box: DOMRect, end: Landing, width: number, fromPile: boolean) {
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const tilt = box.width > box.height ? 90 : 0
  const angle = parseFloat(end.slot?.parentElement?.style.getPropertyValue('--angle') ?? '') || 0
  const size = end.slot ? end.slot.offsetWidth / width : Math.min(.32, 23 / width)
  const bend = Math.max(-52, Math.min(52, dx * .23))
  const lift = Math.max(15, Math.min(60, Math.abs(dy) * .14))
  return Array.from({ length: 33 }, (_, i) => {
    const t = i / 32, u = t * t * (3 - 2 * t), bow = 16 * t * t * (1 - t) * (1 - t)
    const turn = (dx < 0 ? 1 : -1) * 5.6 * Math.sin(2 * Math.PI * t) * Math.sin(Math.PI * t)
    const roll = tilt + (angle - tilt) * u + turn
    const start = fromPile ? .34 : 1
    const scale = start + (size - start) * u + (fromPile ? .47 : .16) * bow
    const px = x + dx * u + bend * bow
    const py = y + dy * u - (lift + (.5 - t) * Math.min(76, Math.abs(dy) * .4)) * bow
    return {
      transform: `translate(${px}px, ${py}px) rotate(${roll}deg) scale(${scale})`,
      opacity: Math.min(1, fromPile ? t * 11 : 1, (1 - t) * (end.slot ? 11 : 5)),
    }
  })
}

function fly(layer: HTMLElement, moves: Animation[], box: DOMRect, end: Landing, event: ZoneMove,
  face: Face | undefined, art: Artwork, delay: number, fromPile: boolean) {
  const side: Side = event.face?.id ? cards[event.face.id].side : event.side
  const width = Math.min(box.width, box.height)
  const piece = document.createElement('div')
  piece.className = 'recallCard ' + side
  piece.style.width = width + 'px'
  const image = previousFace(side, face, art)
  piece.append(image)
  layer.append(piece)
  const timing = { delay: duration(delay), fill: 'both' as const }
  moves.push(piece.animate(recallPath(box, end, width, fromPile), { ...timing, duration: duration(flight) }))

  // Fold a departing face into the player's sleeve. In the other direction,
  // reveal only the exact copy already present in this viewer's own hand.
  const reveal = fromPile && end.slot
  const hide = !fromPile && !end.slot && (event.destination === 'hand' || event.destination === 'deck' ||
    event.destination === 'discard' && side === 'corp')
  if (face?.id && (hide || reveal)) {
    const back = previousFace(side)
    piece.append(back)
    const [first, last] = reveal ? [back, image] : [image, back]
    const fold = { fill: 'both' as const, duration: duration(91) }
    moves.push(first.animate([{ transform: 'rotateY(0deg)' }, { transform: 'rotateY(90deg)' }],
      { ...fold, delay: duration(delay + 179), easing: 'ease-in' }))
    moves.push(last.animate([{ transform: 'rotateY(-90deg)' }, { transform: 'rotateY(0deg)' }],
      { ...fold, delay: duration(delay + 270), easing: 'ease-out' }))
  } else if (!face?.id && box.width > box.height) {
    const logo = image.querySelector('svg')
    if (logo) moves.push(logo.animate([{ rotate: '-90deg' }, { rotate: '0deg' }],
      { ...timing, duration: duration(flight), easing: 'ease-in-out' }))
  }
}

export function animateZoneMoves(events: ZoneMove[], reveals: RevealedCard[], before: View, after: View,
  positions: Map<string, DOMRect>, art: Artwork) {
  const arena = document.querySelector<HTMLElement>('.table .arena')!
  const table = arena.closest('.table')!
  const scrollTop = arena.scrollTop
  return afterBoardScroll(arena, () => {
    const mat = arena.getBoundingClientRect()
    const shift = scrollTop - arena.scrollTop
    const old = events.some(e => e.uid) ? cardLocations(before) : undefined
    const layer = document.createElement('div')
    layer.className = 'recallFlight'
    layer.setAttribute('aria-hidden', 'true')
    table.append(layer)
    const moves: Animation[] = []
    const marked = new Set<string>()
    const destinations = new Map<ZoneMove, Landing & { pile: ReturnType<typeof pileDestination> }>()
    for (const e of events) {
      // The copy can have a new handle or have left hand again already.
      // Never substitute another copy with the same title.
      const card = e.destination === 'hand' && e.side === before.side && e.handUid
        ? arena.querySelector<HTMLElement>('.hand [data-uid="' + CSS.escape(e.handUid) + '"]') : null
      const target = visibleBox(card)
      const pile = pileDestination(table, e.side, mat, e.destination)
      const end = card && target ? { ...settledCenter(card, target), slot: card } : pile
      destinations.set(e, { ...end, pile })
    }
    const flashed = flashReveals(layer, moves, mat, reveals, destinations, art)
    let count = 0
    for (const e of events) {
      const end = destinations.get(e)!
      const { slot: card, pile } = end
      // A follow-up install choice may pan down to the hand. Keep the
      // launch point on the rig, moving it with that same pan.
      const start = e.uid && positions.get(e.uid)
      const prior = start && shift ? new DOMRect(start.x, start.y + shift, start.width, start.height) : start
      const slot = prior && visibleBox(arena, prior)
      const source = !slot && e.from !== 'board' ? pileDestination(table, e.side, mat, e.from) : undefined
      const size = innerWidth < 600 ? 46 : 58
      const box = slot || (source && Math.hypot(source.x - end.x, source.y - end.y) > 28
        ? new DOMRect(source.x - size / 2, source.y - size * .7, size, size * 1.4) : undefined)
      const face = slot && e.uid ? old?.get(e.uid)?.face :
        (card ? after[e.side].hand.find(f => f.uid === e.handUid) : e.face)
      const color = e.side === 'corp' ? '#ffb879' : '#73f5d7'
      let arrival = flashed.get(e) ?? 0
      if (!arrival && box && count < 4) {
        const delay = count++ * 48
        fly(layer, moves, box, end, e, face, art, delay, !slot)
        arrival = delay + flight
      }
      if (card) {
        if (arrival) moves.push(card.parentElement!.animate([{ opacity: 0, zIndex: 0 }, { opacity: 1 }],
          { fill: 'backwards', duration: duration(48), delay: duration(arrival - 48) }))
        moves.push(boardFlash(card, { color, style: 'rim', ms: 305, delay: Math.max(0, arrival - 24), peak: .18 }))
      } else {
        const zone = pileName(e.side, e.destination)
        if (marked.has(zone)) continue
        marked.add(zone)
        if (pile.el) moves.push(boardFlash(pile.el, { color, style: 'halo', ms: 263, delay: arrival, peak: .2 }))
        // Two collapsed piles can share a single anchor. Name both ends
        // instead of sending a card on a round trip to that same point.
        const path = !arrival && !box && e.from !== 'board' ? pileName(e.side, e.from) + ' → ' + zone : zone
        const label = pileCaption(layer, pile, path)
        label.style.setProperty('--light', color)
        moves.push(label.animate([{ opacity: 0 }, { opacity: 1, offset: .15 }, { opacity: 1, offset: .76 }, { opacity: 0 }],
          { delay: duration(Math.max(0, arrival - 65)), duration: duration(405) }))
      }
    }
    if (moves.length) return clearFlight(layer, moves)
    layer.remove()
  })
}

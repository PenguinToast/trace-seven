import { joinMessages, msg } from '../../engine/messages.ts'
import type { Face, Side, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { rival } from '../../protocol.ts'
import type { Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import { cardLocations } from './choiceLabels.ts'
import { cardFlight, handLanding, handSlot, pose, type CardFlight, type Landing } from './cardFlight.ts'
import { sleeveLanding } from './drawMotion.ts'
import { departingArt, holdHand, liftHand } from './handPickup.ts'
import { boardFlash, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { afterBoardScroll } from './motionLifecycle.ts'
import { appendFanFlight, inHostFan } from './fanOrigins.ts'
import { arrivingBacks, takeHandSlot, trackArrivals, type HandSlot } from './handOrigins.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName, type PileZone } from './piles.ts'
import { arrivalLayer, flashReveals } from './revealMotion.ts'
import type { RevealedCard, ZoneMove } from './zoneMoves.ts'
import './zoneMotion.css'

const flight = 437
type Pile = ReturnType<typeof pileDestination>

// Lift free of the row, turn sideways ice upright, then settle at the
// receiving card's actual angle. Keep the same curve at every play speed.
function recallPath(box: DOMRect, end: Landing, width: number, fromPile: boolean, hand?: HandSlot) {
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const tilt = hand?.angle ?? (box.width > box.height ? 90 : 0)
  const angle = end.slot?.angle ?? 0
  const size = end.slot ? end.slot.width / width : Math.min(.32, 23 / width)
  const bend = Math.max(-52, Math.min(52, dx * .23))
  const lift = hand && y < innerHeight / 2 ? -Math.min(78, hand.strip * .52) : Math.max(15, Math.min(60, Math.abs(dy) * .14))
  return Array.from({ length: 33 }, (_, i) => {
    const t = i / 32, u = t * t * (3 - 2 * t), bow = 16 * t * t * (1 - t) * (1 - t)
    const turn = (dx < 0 ? 1 : -1) * 5.6 * Math.sin(2 * Math.PI * t) * Math.sin(Math.PI * t)
    const roll = tilt + (angle - tilt) * u + turn
    const start = fromPile ? .34 : 1
    const scale = start + (size - start) * u + (fromPile ? .47 : .16) * bow
    const px = x + dx * u + bend * bow
    const py = y + dy * u - (lift + (.5 - t) * Math.min(76, Math.abs(dy) * .4)) * bow
    return pose(px, py, roll, scale, Math.min(1, fromPile ? t * 11 : 1, (1 - t) * (end.slot ? 11 : 5)))
  })
}

function fly(batch: CardFlight, box: DOMRect, end: Landing, event: ZoneMove,
  face: Face | undefined, art: Artwork, delay: number, fromPile: boolean, hand?: HandSlot) {
  const { layer, fx } = batch
  const side: Side = event.face?.id ? cards[event.face.id].side : event.side
  const width = hand?.width ?? Math.min(box.width, box.height)
  const piece = document.createElement('div')
  piece.className = 'recallCard ' + side
  piece.style.width = width + 'px'
  const image = hand ? departingArt(hand) : previousFace(side, face, art)
  piece.append(image)
  const root = hand ? liftHand(batch, hand, delay) : layer
  arrivalLayer(batch, root, end, delay + flight).append(piece)
  fx(piece, recallPath(box, end, width, fromPile, hand), flight, delay)

  // Fold a departing face into the player's sleeve. In the other direction,
  // reveal only the exact copy already visible in a hand on the mat.
  const hidden = end.slot?.el.matches('.fanBack')
  const reveal = fromPile && end.slot && !hidden
  const hide = !fromPile && (!end.slot || hidden) && (event.destination === 'hand' || event.destination === 'deck' ||
    event.destination === 'discard' && side === 'corp')
  if (image.matches('.cardart') && (hide || reveal)) {
    const back = previousFace(side)
    if (hidden) back.classList.add('departingBack')
    piece.append(back)
    const [first, last] = reveal ? [back, image] : [image, back]
    fx(first, [{ rotate: 'y 0deg' }, { rotate: 'y 90deg' }], 91, delay + 179, 'ease-in')
    fx(last, [{ rotate: 'y -90deg' }, { rotate: 'y 0deg' }], 91, delay + 270, 'ease-out')
  } else if (hidden) {
    image.classList.add('departingBack')
  } else if (!face?.id && box.width > box.height) {
    const logo = image.querySelector('svg')
    if (logo) fx(logo, [{ rotate: '-90deg' }, { rotate: '0deg' }], flight, delay, 'ease-in-out')
  }
  return piece
}

export function animateZoneMoves(events: ZoneMove[], reveals: RevealedCard[], before: View, after: View,
  positions: Map<string, DOMRect>, art: Artwork) {
  const arena = document.querySelector<HTMLElement>('.table .arena')!
  const table = arena.closest<HTMLElement>('.table')!
  const scrollTop = arena.scrollTop
  const outgoing = new Map<ZoneMove, HandSlot>()
  for (const move of events) if (move.from === 'hand') {
    const slot = takeHandSlot(positions, move.side, move.uid)
    if (slot) outgoing.set(move, slot)
  }
  // A reveal can begin a run in the same frame. On a stacked mat the
  // new run controls resize the receiving fan while its row is gliding.
  const linked = reveals.some(r => r.move && r.move.side !== after.side)
  const ready = linked ? () => !table.querySelector('.opponentFan')?.parentElement
    ?.getAnimations({ subtree: true }).some(a => a.id === 'boardMotion' && a.playState === 'running') : undefined
  return afterBoardScroll(table, () => {
    const mat = arena.getBoundingClientRect()
    const shift = scrollTop - arena.scrollTop
    const old = events.some(e => e.uid) ? cardLocations(before) : undefined
    // Measure each pile once for this settled board, before animating
    // any card. A batch often sends the entire hand to the same pile.
    const piles = new Map<string, Pile>()
    function getPile(side: Side, zone: PileZone) {
      const key = side + '/' + zone
      let pile = piles.get(key)
      if (!pile) {
        pile = pileDestination(table, side, mat, zone)
        piles.set(key, pile)
      }
      return pile
    }
    const size = innerWidth < 600 ? 46 : 58
    const paths = new Map<ZoneMove, Landing & { box?: DOMRect; fromPile: boolean }>()
    const backs = arrivingBacks(table, rival(after.side))
    for (const e of events) {
      // The copy can have a new handle or have left hand again already.
      // Never substitute another copy with the same title.
      const back = e.destination === 'hand' && e.side !== after.side && backs.shift()
      const card = e.destination === 'hand' && e.handUid ? handSlot(table, e.handUid) : null
      const end: Landing = (back ? sleeveLanding(back) : card && handLanding(card)) ?? getPile(e.side, e.destination)
      // A follow-up install choice may pan down to the hand. Keep the
      // launch point on the rig, moving it with that same pan.
      const start = e.from !== 'hand' && e.uid && positions.get(e.uid)
      const prior = start && shift ? new DOMRect(start.x, start.y + shift, start.width, start.height) : start
      const slot = start && inHostFan(start) ? start : outgoing.get(e)?.box ?? (prior && visibleBox(arena, prior))
      const source = !slot && e.from !== 'board' ? getPile(e.side, e.from) : undefined
      const box = slot || (source && Math.hypot(source.x - end.x, source.y - end.y) > 28
        ? new DOMRect(source.x - size / 2, source.y - size * .7, size, size * 1.4) : undefined)
      paths.set(e, { ...end, box, fromPile: !slot })
    }
    const batch = cardFlight('recallFlight')
    const { layer, moves } = batch
    const flashed = flashReveals(batch, table, mat, reveals, paths, art)
    if ([...paths.values()].some(path => inHostFan(path.box))) appendFanFlight(layer)
    else table.append(layer)
    const marked = new Set<Pile>()
    const landings = new Map<HTMLElement, HTMLElement>()
    let count = 0
    for (const [e, end] of paths) {
      const { box, fromPile } = end
      const card = end.slot?.el
      const face = !fromPile && e.uid ? old?.get(e.uid)?.face :
        (card ? after[e.side].hand.find(f => f.uid === e.handUid) : e.face)
      const color = e.side === 'corp' ? '#ffb879' : '#73f5d7'
      const revealed = flashed.get(e)
      let arrival = revealed?.time ?? 0
      let piece = revealed?.piece
      const hand = outgoing.get(e)
      if (!arrival && box && (count < 4 || hand || card)) {
        const delay = Math.min(count++, 5) * 48
        piece = fly(batch, box, end, e, face, art, delay, fromPile, hand)
        arrival = delay + flight
      }
      if (card) {
        if (piece) landings.set(card, piece)
        if (arrival) moves.push((card.closest('.cardWrap') ?? card).animate([{ opacity: 0, zIndex: 0 }, { opacity: 1 }],
          { fill: 'backwards', duration: duration(48), delay: duration(arrival - 48) }))
        moves.push(boardFlash(card, { color, style: 'rim', ms: 305, delay: Math.max(0, arrival - 24), peak: .18 }))
      } else {
        const zone = pileName(e.side, e.destination)
        const pile = getPile(e.side, e.destination)
        if (marked.has(pile)) continue
        marked.add(pile)
        if (pile.el) moves.push(boardFlash(pile.el, { color, style: 'halo', ms: 263, delay: arrival, peak: .2 }))
        // Two collapsed piles can share a single anchor. Name both ends
        // instead of sending a card on a round trip to that same point.
        const path = !arrival && !box && e.from !== 'board'
          ? joinMessages([msg(pileName(e.side, e.from)), msg(zone)], ' → ') : msg(zone)
        const label = pileCaption(layer, pile, path)
        label.style.setProperty('--light', color)
        moves.push(label.animate([{ opacity: 0 }, { opacity: 1, offset: .15 }, { opacity: 1, offset: .76 }, { opacity: 0 }],
          { delay: duration(Math.max(0, arrival - 65)), duration: duration(405) }))
      }
    }
    if (moves.length) return trackArrivals(layer, moves, landings)
    layer.remove()
  }, { ready, prepare: events.some(e => e.destination === 'hand'), hold: holdHand([...outgoing.values()]) })
}

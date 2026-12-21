import { cards } from '../../catalog.ts'
import type { InstallEvent, Side } from '../../types.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { boardFlash, cancelCardFlip, flightTile, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { appendEffect, prepareFlight, trackFlight } from './motionLifecycle.ts'
import { pileDestination } from './pileAnchor.ts'
import { appendFanFlight, inHostFan } from './fanOrigins.ts'
import { type HandSlot } from './handOrigins.ts'
import { departingArt, holdHand, liftHand } from './handPickup.ts'
import { drawAccent } from './playAccent.ts'
import { playDesign } from './playDesigns.ts'
import './installMotion.css'

// Launch from a known slot on this mat or the same public pile anchor as
// a return. A private swap can omit its source pile altogether.
type Origin = { x: number; y: number; width?: number; fan?: boolean }

export function installStart(table: Element, event?: InstallEvent, hand?: DOMRect, slot?: HandSlot): Origin | undefined {
  if (slot) return { x: midX(slot.box), y: midY(slot.box), width: slot.width }
  if (hand && inHostFan(hand)) return { x: midX(hand), y: midY(hand), width: hand.width, fan: true }
  if (!event) {
    if (hand && visibleBox(table, hand)) return { x: midX(hand), y: midY(hand), width: hand.width }
    return
  }
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  if (hand?.width && midX(hand) >= mat.left && midX(hand) <= mat.right &&
      (midY(hand) >= mat.top || !table.classList.contains(event.side) && event.zone === 'hand') &&
      midY(hand) < Math.min(mat.bottom, innerHeight))
    return { x: midX(hand), y: midY(hand), width: hand.width }
  if (event.zone === 'hand' || event.zone === 'deck' || event.zone === 'discard')
    return pileDestination(table, event.side, mat, event.zone)
}

export function animateInstall(card: HTMLElement, event: InstallEvent, hand?: DOMRect, slot?: HandSlot, design?: string) {
  const art = card.querySelector<HTMLElement>(':scope > :is(.cardart, .cardback)')
  if (!art) return
  // The install replaces the ordinary new-card flip. The button and
  // its actions remain live even while the illustration is in transit.
  cancelCardFlip(art)
  // These initial numbers stay hidden until landing. If the trip is
  // interrupted, reveal their final values alongside the live change tally.
  for (const number of card.querySelectorAll('.token > span'))
    for (const move of number.getAnimations())
      if (move instanceof CSSAnimation && move.animationName === 'counterChange') move.finish()
  return prepareFlight(card, () => {
    if (art.parentElement !== card) return
    const target = flightTile(card)
    const end = target.getBoundingClientRect()
    if (!visibleBox(target, end))
      return exitHand(card, end, event.side, () => art.cloneNode(true) as HTMLElement, slot)
    const table = card.closest('.table')!
    const start = installStart(table, event, hand, slot)
    return land(card, art, event, end, start, slot, design)
  }, undefined, slot && holdHand([slot]))
}

// Take the visible printing with us. From a hidden fan only the
// destination as rendered for this viewer can supply the other side.
export function installPrint(batch: CardFlight, destination: () => HTMLElement, width: number, height: number, slot?: HandSlot) {
  const { layer, fx } = batch
  const tile = slot ? document.createElement('div') : destination()
  Object.assign(tile.style, { width: width + 'px', height: height + 'px' })
  if (!slot) {
    layer.append(tile)
    return tile
  }
  tile.className = 'installPrint'
  liftHand(batch, slot, 0).append(tile)
  const source = departingArt(slot)
  tile.append(source)
  if (slot.back) {
    const next = destination()
    if (next.classList.contains('cardback')) {
      // A facedown Corp install stays on its back all the way to the server.
      source.style.transform = 'none'
      fx(source, [{ transform: 'rotate(180deg)' }, { transform: 'none' }], 345, 0, 'ease-in-out')
      if (next.classList.contains('sideways')) {
        source.classList.add('sideways')
        const mark = source.querySelector('svg')
        if (mark) fx(mark, [{ transform: 'none' }, { transform: 'rotate(-90deg)' }], 345, 0, 'ease-in-out')
      }
    } else {
      tile.append(next)
      fx(source, [{ rotate: 'y 0deg', opacity: 1 }, { rotate: 'y 90deg', opacity: 1 }], 78, 34, 'ease-in')
      fx(next, [{ rotate: 'y -90deg' }, { rotate: 'y 0deg' }], 88, 112, 'ease-out')
    }
  }
  return tile
}

// A pending decision can keep the destination outside the scrollport.
// Let a visible card travel to that edge instead of dropping it after the pan.
export function exitHand(target: HTMLElement, end: DOMRect, side: Side, destination: () => HTMLElement, slot?: HandSlot) {
  if (!slot || !end.width) return
  const table = target.closest('.table')!
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const row = target.closest('.rig, .serverrow')?.getBoundingClientRect() ?? mat
  const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n))
  const x = clamp(clamp(midX(end), row.left, row.right), Math.max(0, mat.left), Math.min(innerWidth, mat.right))
  const y = clamp(clamp(midY(end), row.top, row.bottom), Math.max(0, mat.top), Math.min(innerHeight, mat.bottom))
  const name = 'installFlight ' + (target.matches('.hostTab') ? 'hostFlight ' : '') + side
  const batch = cardFlight(name, { fill: 'backwards' })
  const tile = installPrint(batch, destination, slot.width, slot.strip, slot)
  const pose = (x: number, y: number, angle: number, scale: number) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) rotate(${angle}deg) scale(${scale})`
  batch.fx(tile, [
    { opacity: 1, transform: pose(midX(slot.box), midY(slot.box), slot.angle, 1) },
    { opacity: 1, transform: pose(x, y, 0, 0) },
  ], 340, 0, 'ease-in-out')
  appendEffect(table, batch.layer)
  return trackFlight(batch.moves, () => batch.layer.remove(), [target], { input: 'finish' })
}

function land(card: HTMLElement, art: HTMLElement, event: InstallEvent, end: DOMRect, start?: Origin, slot?: HandSlot, design?: string) {
  // All Corp roots behave alike. Orientation follows the public board
  // slot, never a hidden card's identity or type.
  const ice = event.side === 'corp' && !!card.closest('.icebank')
  const build = event.side === 'runner' && event.id && cards[event.id].type === 'program'
  const width = ice ? end.height : end.width
  const tx = midX(end), ty = midY(end)
  const x = start?.x ?? tx, y = start?.y ?? ty
  const size = slot ? slot.width / width : start?.width ? Math.min(2.2, start.width / width) : .45
  const bend = -Math.min(60, Math.abs(tx - x) * .24)
  const name = 'installFlight ' + (build ? '' : 'installSlide ') + event.side
  const batch = cardFlight(name, { fill: 'backwards', easing: 'ease-out' })
  const { layer, moves, fx } = batch
  function destination() {
    // Clone exactly what is on this viewer's mat, including the Corp
    // back. Never look up the art of an unrevealed installation.
    const src = art.cloneNode(true) as HTMLElement
    if (ice) src.classList.add('sideways')
    return src
  }
  const tile = () => installPrint(batch, destination, width, ice ? end.width : end.height, slot)
  const pose = (x: number, y: number, z: number, roll: number, tilt = 0) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) perspective(660px) rotate(${roll}deg) rotateY(${tilt}deg) scale(${z})`
  if (start) {
    const svg = document.createElementNS(svgNS, 'svg')
    layer.append(svg)
    trace(svg, moves, `M${x} ${y} Q${(x + tx) / 2} ${(y + ty) / 2 + 2 * bend} ${tx} ${ty}`,
      22, build ? 200 : 368)
  }
  let wire: HTMLElement | undefined
  let landing: number
  const fly = (ms: number) => {
    const piece = tile()
    const frames = Array.from({ length: 21 }, (_, i) => {
      const t = i / 20, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
      return {
        offset: t, opacity: build ? 1 : Math.min(1, (1 - t) * 15),
        transform: pose(x + (tx - x) * u, y + (ty - y) * u + bend * bow,
          size + (1 - size) * u + .13 * bow,
          (slot?.angle ?? -4) * (1 - u) + (ice ? 90 * u : 0) + 7 * bow, 13 * bow),
      }
    })
    fx(piece, frames, ms, 0, 'linear')
    return piece
  }
  if (build) {
    // Close the moving print into the same line that opens on the rig.
    const delay = slot ? 278 : start ? 180 : 76
    if (slot) fx(fly(delay), [
      { clipPath: 'inset(0)' }, { clipPath: 'inset(48% 0)' },
    ], 80, delay - 80, 'ease-in')
    else if (start?.width) fx(tile(), [
      { opacity: 1, transform: pose(x, y, size, -4) },
      { opacity: .9, filter: 'brightness(1.4)', offset: .5 },
      { opacity: 0, transform: pose(x, y - 16, size * .54, 0) },
    ], 121)
    // Local light bars follow the artwork, even while the card is hovered.
    wire = document.createElement('span')
    wire.className = 'installBuild'
    wire.setAttribute('aria-hidden', 'true')
    card.append(wire)
    const open = slot ? 160 : 258
    landing = delay + open
    fx(wire, [{ opacity: 0, scale: .4 }, { opacity: 1, scale: 1, offset: delay / landing },
      { opacity: 1, offset: .85 }, { opacity: 0 }], landing)
    fx(art, [{ clipPath: 'inset(50% 0)' }, { clipPath: 'inset(0% 0)' }], open, delay, 'ease-in-out')
    for (const direction of [-1, 1]) {
      const bar = document.createElement('i')
      wire.append(bar)
      fx(bar, [{ opacity: 0 }, { opacity: 1, offset: .1 }, { opacity: 1, offset: .9 },
        { opacity: 0, translate: '0 ' + direction * 50 + '%' }], open, delay, 'ease-in-out')
    }
  } else {
    landing = start ? 393 : 238
    fly(landing)
    fx(art, [{ opacity: 0 }, { opacity: 1, scale: .986, offset: .36 }, {}], 105, landing - 34)
  }
  // Include controls that a later snapshot mounts while the art is
  // travelling. The landing button itself always accepts input.
  if (start?.fan) appendFanFlight(layer)
  else appendEffect(card.closest('.table')!, layer)
  card.dataset.installing = ''
  const arrival = moves.at(-1)!
  arrival.onfinish = () => { delete card.dataset.installing }
  const color = event.side === 'corp' ? '#ffb879' : '#73f5d7'
  const glow = boardFlash(card, { color, style: 'rim', ms: 230, delay: landing - 36, peak: .24, easing: 'ease-out' })
  moves.push(glow)
  // On the landed print only. Keep the controls' normal arrival time
  // and the same input, reframe and cancellation rules as the trip.
  const accent = !build && event.id && design && art.matches('.cardart') && playDesign(event.id, design)
  if (accent && accent.inset) {
    wire = document.createElement('span')
    wire.className = 'installAccent'
    wire.setAttribute('aria-hidden', 'true')
    art.after(wire)
    drawAccent(accent, wire, (el, frames, ms) => fx(el, frames, ms, landing, 'linear'))
  }
  return trackFlight(moves, () => {
    arrival.onfinish = null
    delete card.dataset.installing
    layer.remove()
    wire?.remove()
  }, [card], { end: moves.at(-1), input: 'finish' })
}

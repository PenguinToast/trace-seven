import { msg } from '../../engine/messages.ts'
import { type Artwork } from '../cards/artwork.ts'
import type { Face, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { boardFlash, midX, midY, previousFace, svgNS, trace } from './motionElements.ts'
import { finishDeparture, trackFlight } from './motionLifecycle.ts'
import { pileAnchor, pileCaption, pileDestination } from './pileAnchor.ts'
import { discardName, extraPiles } from './piles.ts'

type Start = { box?: DOMRect; face: Face }
type End = ReturnType<typeof pileDestination>

function arrivalPulse(el: Element, side: Side, removed: boolean, delay = 0) {
  const color = removed ? '#d0b1ff' : side === 'corp' ? '#baace9' : '#73f5d7'
  return boardFlash(el, { color, style: 'halo', ms: 365, delay, peak: .18 })
}

export function pulseDiscard(table: Element, side: Side) {
  const target = pileAnchor(table, side, 'discard')
  if (target) return trackFlight([arrivalPulse(target.el, side, false)], () => {}, [target.el], { input: 'finish' })
}

function fly(
  layer: HTMLElement, svg: SVGSVGElement, moves: Animation[],
  box: DOMRect, face: Face, side: Side, end: End, removed: boolean, cardArt: Artwork,
) {
  const piece = document.createElement('div')
  piece.className = 'landingCard'
  Object.assign(piece.style, { left: box.x + 'px', top: box.y + 'px', width: box.width + 'px', height: box.height + 'px' })
  const sheet = document.createElement('div')
  const art = previousFace(side, face, cardArt)
  if (box.width > box.height) {
    art.classList.add('sideways')
    Object.assign(art.style, { width: box.height + 'px', height: box.width + 'px', rotate: '90deg' })
  }
  sheet.append(art)
  piece.append(sheet)
  layer.append(piece)
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const bend = Math.max(-38, Math.min(38, dx * .22)), rise = -Math.abs(bend) * .85
  const path = `M${x} ${y} Q${x + dx / 2 + 2 * bend} ${y + dy / 2 + 2 * rise} ${end.x} ${end.y}`
  if (removed) {
    // Echo closes the artwork between two lines. Only the light travels
    // to Removed; this must never look like trashing into a discard pile.
    moves.push(sheet.animate([{ clipPath: 'inset(0)' }, { clipPath: 'inset(50% 0)' }],
      { duration: duration(175), fill: 'forwards' }))
    for (const sign of [-1, 1]) {
      const edge = document.createElement('i')
      piece.append(edge)
      moves.push(edge.animate([
        { translate: `0 ${sign * box.height / 2}px`, opacity: 0 },
        { opacity: 1, offset: .13 },
        { translate: '0 0', scale: '1 1', offset: .7, easing: 'ease-out' },
        { translate: '0 0', scale: '.04 1', opacity: 0 },
      ], duration(250)))
    }
    trace(svg, moves, path, 152, 220)
  } else {
    // The intact card and its trail follow the same quadratic curve.
    trace(svg, moves, path, 0, 328)
    moves.push(piece.animate(Array.from({ length: 15 }, (_, i) => {
      const t = i / 14, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
      return {
        opacity: Math.min(1, (1 - t) * 7),
        transform: `translate(${u * dx + bow * bend}px,${u * dy + bow * rise}px) rotate(${Math.sign(bend) * 15 * bow}deg) scale(${1 - .88 * u})`,
      }
    }), { duration: duration(328), fill: 'forwards' }))
  }
}

export function landCards(table: Element, side: Side, zone: 'discard' | 'removed', origins: Start[], cardArt: Artwork,
  { hurry = false, delay = 0 } = {}) {
  const arena = table.querySelector('.arena')!.getBoundingClientRect()
  const end = pileDestination(table, side, arena, zone)
  const removed = zone === 'removed'
  const layer = document.createElement('div')
  layer.className = 'playLanding ' + side
  layer.dataset.destination = zone
  layer.setAttribute('aria-hidden', 'true')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  table.append(layer)
  const moves: Animation[] = []
  const shown = origins.filter((item): item is Required<Start> => !!item.box).slice(0, 3)
  // The innermost operation resolves first. Keep that face on top,
  // offsetting its callers just enough to show the stack behind it.
  for (let i = shown.length - 1; i >= 0; i--) {
    const { box, face } = shown[i]
    const overlap = shown.slice(0, i).filter(item => item.box.x === box.x && item.box.y === box.y).length
    const dx = overlap * Math.min(23, box.width * .31) * (midX(box) > innerWidth / 2 ? -1 : 1)
    const start = overlap ? new DOMRect(box.x + dx, box.y - overlap * 5, box.width, box.height) : box
    fly(layer, svg, moves, start, face, side, end, removed, cardArt)
  }
  const arrival = shown.length ? (removed ? 325 : 282) : 0
  if (end.el) moves.push(arrivalPulse(end.el, side, removed, arrival))
  const title = removed ? extraPiles.removed.title : discardName(side)
  const badge = pileCaption(layer, end, origins.length > 1 ? msg('{0} ×{1}', msg(title), origins.length) : msg(title))
  const labelStart = end.el ? arrival : 0
  moves.push(badge.animate([
    { opacity: 0, transform: 'translateY(5px)' }, { opacity: 1, offset: .13 },
    { opacity: 1, offset: .73 }, { opacity: 0 },
  ], { delay: duration(labelStart), duration: duration(arrival + 470 - labelStart) }))
  // Give the hit or score the first beat, then move the operation. The
  // same input that cancels a flight also cancels the pending landing.
  if (delay) {
    for (const move of moves) {
      const effect = move.effect!
      effect.updateTiming({ delay: effect.getTiming().delay! + duration(delay) })
    }
    moves.unshift(layer.animate([{ opacity: 0 }, { opacity: 0 }], duration(delay)))
  }
  if (hurry) for (const move of moves) move.playbackRate = 1.8
  return finishDeparture(layer, moves, end.el ?? table)
}

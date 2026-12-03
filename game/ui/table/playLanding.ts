import { type Artwork } from '../cards/artwork.ts'
import type { Face, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { clearOnInteraction, midX, midY, previousFace, svgNS, trace } from './motionElements.ts'
import { pileDestination } from './pileAnchor.ts'
import { discardName, extraPiles } from './piles.ts'

type Start = { box?: DOMRect; face: Face }
type End = ReturnType<typeof pileDestination>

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

export function landCards(table: Element, side: Side, zone: 'discard' | 'removed', origins: Start[], cardArt: Artwork, hurry = false) {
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
  const shown = new Set<string>()
  for (const { box, face } of origins) {
    if (!box || shown.size >= 3) continue
    const slot = box.x + ',' + box.y
    if (shown.has(slot)) continue
    shown.add(slot)
    fly(layer, svg, moves, box, face, side, end, removed, cardArt)
  }
  const arrival = shown.size ? (removed ? 325 : 282) : 0
  if (end.el) {
    const color = removed ? '#d0b1ff' : side === 'corp' ? '#baace9' : '#73f5d7'
    moves.push(end.el.animate([
      {}, { color: 'white', boxShadow: `0 0 16px ${color}99, inset 0 0 15px ${color}66`, offset: .18 }, {},
    ], { delay: duration(arrival), duration: duration(365) }))
  }
  // Name the actual destination, even when its count is folded away.
  const badge = document.createElement('span')
  badge.className = 'playArrival'
  badge.textContent = removed ? extraPiles.removed.title : discardName(side)
  const half = removed ? 78 : 55
  badge.style.left = Math.max(half, Math.min(innerWidth - half, end.x)) + 'px'
  const y = !end.el ? end.y : end.el.matches('.node span') ? end.y + 24 :
    end.y < innerHeight * .5 ? end.el.getBoundingClientRect().bottom + 14 : end.top - 14
  badge.style.top = Math.max(17, Math.min(innerHeight - 17, y)) + 'px'
  layer.append(badge)
  const delay = end.el ? arrival : 0
  moves.push(badge.animate([
    { opacity: 0, transform: 'translateY(5px)' }, { opacity: 1, offset: .13 },
    { opacity: 1, offset: .73 }, { opacity: 0 },
  ], { delay: duration(delay), duration: duration(arrival + 470 - delay) }))
  for (const move of moves) {
    move.id = 'boardMotion'
    if (hurry) move.playbackRate = 1.8
  }
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    for (const move of moves) move.cancel()
  }, end.el ?? table)
}

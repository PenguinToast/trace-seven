import type { Face, Side, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { handAngle } from './drawFeedback.ts'
import { boardFlash, clearFlight, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { discardName } from './piles.ts'
import type { ZoneMove } from './zoneMoves.ts'
import './discardMotion.css'

type Cell = { box: DOMRect; labels: Node[] }

// The picker has its own scrollport. Read it on confirmation, while the
// player can still see the checked copies and the ones they're keeping.
export function discardGrid(table: HTMLElement) {
  const scroll = table.querySelector('.discardScroll')
  if (!scroll) return
  const bounds = scroll.getBoundingClientRect()
  const cells = new Map<string, Cell>()
  for (const cell of scroll.querySelectorAll<HTMLElement>('.discardSlot')) {
    const box = visibleBox(cell)
    if (!box || midY(box) < bounds.top || midY(box) >= bounds.bottom ||
        midX(box) < bounds.left || midX(box) >= bounds.right) continue
    const labels = [...cell.querySelectorAll('.discardMark, b')].map(el => el.cloneNode(true))
    cells.set(cell.dataset.uid!, { box, labels })
  }
  return { cells, mat: scroll.closest('.arena')!.getBoundingClientRect(), bounds }
}

const pose = (x: number, y: number, angle: number, size: number, opacity = 1) => ({
  transform: `translate(${x}px, ${y}px) rotate(${angle}deg) scale(${size})`, opacity,
})

// Lift first, then peel away along the same curve as the light trail.
function slip(box: DOMRect, angle: number, end: { x: number; y: number }) {
  const x = midX(box), y = midY(box), dx = end.x - x, dy = end.y - y
  const lift = Math.min(box.height * .22, Math.max(0, y - box.height * .6))
  // The desktop Heap can sit level with the hand. Clear the kept cards
  // even when the trip is almost entirely horizontal.
  const bend = Math.min(120, Math.min(y - lift, end.y) * .58,
    Math.max(Math.abs(dy) * .235, Math.min(Math.abs(dx) * .25, box.height * .7)))
  const turn = dx > 0 ? 1 : -1
  const size = Math.min(.5, 25 / box.width)
  const trail: Keyframe[] = []
  const length = Math.min(box.width * 1.8, Math.hypot(dx, dy) * .55)
  const frames = Array.from({ length: 25 }, (_, i) => {
    const t = i / 24
    const up = 1 - Math.max(0, 1 - t * 2.74) ** 3
    const run = Math.max(0, (356 * t - 58) / 298)
    const u = run * run * (3 - 2 * run), bow = 4 * u * (1 - u)
    const px = x + dx * u, py = y + dy * u - lift * up * (1 - u) - bend * bow
    const slope = Math.atan2(dy + lift - 4 * bend * (1 - 2 * u), Math.abs(dx))
    trail.push({ opacity: bow * .92,
      transform: `translate(${px}px, ${py}px) rotate(${turn * slope}rad) scaleX(${turn * length * bow / 100})` })
    return pose(px, py,
      angle * (1 - up) + turn * (6 * up * (1 - u) + 8 * bow),
      (1 + .085 * up) * (1 - u) + size * u, Math.min(1, 7 * (1 - t)))
  })
  return { frames, trail }
}

export function animateDiscards(events: ZoneMove[], before: View, positions: Map<string, DOMRect>,
  grid: ReturnType<typeof discardGrid>, art: Artwork) {
  const table = document.querySelector<HTMLElement>('.table')!
  const arena = table.querySelector<HTMLElement>('.arena')!
  const mat = arena.getBoundingClientRect()
  const layer = document.createElement('div')
  layer.className = 'slipstream'
  layer.setAttribute('aria-hidden', 'true')
  table.append(layer)
  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0) {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' }))
  }

  function card(parent: Element, side: Side, face: Face | undefined, width: number, cell?: Cell, delay = 0) {
    const el = document.createElement('div')
    el.className = 'slipCard ' + side
    el.style.width = width + 'px'
    const image = previousFace(side, face, art)
    el.append(image)
    parent.append(el)
    if (cell) {
      // Short landscape trays crop the art at the bottom. Unfold that
      // edge during lift without shifting the printed title on frame one.
      const cut = width / .715 - cell.box.height
      if (cut > 1) fx(el, [
        { translate: `-50% calc(-50% + ${cut / 2}px)`, clipPath: `inset(0 0 ${cut}px 0 round 6%)` },
        { translate: '-50% -50%', clipPath: 'inset(0 round 6%)' },
      ], 95, delay)
      const labels = document.createElement('span')
      labels.className = 'markDiscard'
      labels.style.height = cell.box.height + 'px'
      labels.append(...cell.labels)
      el.append(labels)
      fx(labels, [{ opacity: 1 }, { opacity: 0 }], 78)
    }
    return { el, image }
  }

  // The flat picker and the fanned hand are different, clipped rows.
  // Bridge the gap in screen space. Replay already glides the real fan.
  if (grid) {
    const fan = document.createElement('div')
    fan.className = 'slipFan'
    layer.append(fan)
    // On phones the new controls can take up the picker's last row.
    // Leave the old edge visible until those cards have lifted away.
    const hand = arena.querySelector('.hand')?.getBoundingClientRect()
    const clip = (bottom: number) =>
      `inset(${mat.top}px ${innerWidth - mat.right}px ${innerHeight - bottom}px ${mat.left}px)`
    const bottom = hand?.bottom ?? mat.bottom
    fx(fan, [{ clipPath: clip(Math.max(grid.mat.bottom, bottom)) }, { clipPath: clip(bottom) }], 320, 55)
    const own = before[before.side].hand
    for (const target of arena.querySelectorAll<HTMLElement>('.hand .face[data-uid]')) {
      const uid = target.dataset.uid!, cell = grid.cells.get(uid)
      const face = own.find(f => f.uid === uid)
      if (!face) continue
      const wrap = target.parentElement!
      if (!cell) {
        fx(wrap, [{ opacity: 0 }, { opacity: 1 }], 174, 110)
        continue
      }
      const { box } = cell, final = target.getBoundingClientRect()
      const { el } = card(fan, before.side, face, box.width, cell)
      const angle = parseFloat(wrap.style.getPropertyValue('--angle'))
      const wait = 28 + Math.abs(angle) * 4
      const end = pose(midX(final), midY(final), angle, target.offsetWidth / box.width)
      fx(el, [
        { ...pose(midX(box), midY(box), 0, 1), easing: 'ease-in-out' },
        { ...end, offset: .96 }, { ...end, opacity: 0 },
      ], 339, wait)
      fx(wrap, [{ opacity: 0 }, { opacity: 1 }], 28, wait + 311)
    }
  }
  for (const side of new Set(events.map(e => e.side))) {
    const group = events.filter(e => e.side === side)
    const pile = pileDestination(table, side, mat, 'discard')
    const hand = pileDestination(table, side, mat, 'hand')
    const cards = before[side].hand
    const stagger = Math.min(78, 225 / Math.max(1, group.length - 1))
    let arrival = 0
    for (const [i, move] of group.entries()) {
      const face = move.uid ? cards.find(f => f.uid === move.uid) : undefined
      const cell = face && grid?.cells.get(face.uid)
      const origin = face && !grid ? positions.get(face.uid) : undefined
      const old = origin && visibleBox(arena, origin)
      // Hidden hands supply a count and sleeves only. If both compact
      // pile anchors coincide, just pulse the destination.
      const source = face && grid
        ? { x: midX(grid.bounds), y: Math.min(midY(grid.bounds), grid.mat.bottom - 30) } : hand
      if (!cell && !old && (i >= 4 || Math.hypot(source.x - pile.x, source.y - pile.y) < 28)) continue
      const box = cell?.box ?? old ?? new DOMRect(source.x - 21, source.y - 29, 42, 58)
      const angle = old && face ? handAngle(cards.indexOf(face), cards.length) : 0
      const { frames, trail } = slip(box, angle, pile)
      const streak = document.createElement('i')
      streak.className = 'slipTrail ' + side
      layer.append(streak)
      const delay = i * stagger
      const { el, image } = card(layer, side, face, box.width, cell, delay)
      if (!cell && !old) frames[0].opacity = 0
      fx(el, frames, 356, delay)
      fx(streak, trail, 356, delay)
      if (face && side === 'corp') {
        const back = previousFace(side)
        el.append(back)
        fx(image, [{ rotate: 'y 0deg', easing: 'ease-in' }, { rotate: 'y 90deg' }], 72, delay + 103)
        fx(back, [{ rotate: 'y -90deg', easing: 'ease-out' }, { rotate: 'y 0deg' }], 72, delay + 175)
      }
      arrival = delay + 356
    }
    const color = side === 'corp' ? '#ffb879' : '#73f5d7'
    if (pile.el) moves.push(boardFlash(pile.el, { color, style: 'halo', ms: 263, delay: arrival, peak: .24 }))
    const label = pileCaption(layer, pile, discardName(side) + ' +' + group.length)
    label.style.setProperty('--light', color)
    fx(label, [{ opacity: 0 }, { opacity: 1, offset: .15 }, { opacity: 1, offset: .76 }, { opacity: 0 }],
      405, Math.max(0, arrival - 65))
  }
  return clearFlight(layer, moves, table)
}

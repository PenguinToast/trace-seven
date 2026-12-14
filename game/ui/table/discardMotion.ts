import { msg } from '../../engine/messages.ts'
import type { Face, Side, View } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import { copyChoiceTile } from '../cards/pickMotion.ts'
import { cardFlight, pose } from './cardFlight.ts'
import { handAngle, opponentAngle } from './drawFeedback.ts'
import { boardFlash, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import { handOrigin, pileCaption, pileDestination } from './pileAnchor.ts'
import { discardName } from './piles.ts'
import type { ZoneMove } from './zoneMoves.ts'
import './discardMotion.css'

type Cell = { box: DOMRect; tile: HTMLElement; crop?: string }

// Place the full face behind its tile's frame. Compact tiles center and
// crop a larger image, with the illustration lower down on ice.
function cropTransform(image: HTMLImageElement, box: DOMRect, full: boolean) {
  const art = image.getBoundingClientRect()
  const ratio = image.naturalWidth / image.naturalHeight || .715
  const height = full ? art.height : Math.max(art.height, art.width / ratio)
  const width = full ? art.width : height * ratio
  const anchor = parseFloat(getComputedStyle(image).objectPosition.split(' ')[1]) / 100
  const offset = midY(art) - midY(box) + (height - art.height) * (.5 - anchor)
  return `translateY(${offset}px) scale(${width / box.width}, ${height * .715 / box.width})`
}

// The picker has its own scrollport. Read it on confirmation, while the
// player can still see the checked copies and the ones they're keeping.
export function discardGrid(table: HTMLElement) {
  const scroll = table.querySelector('.discardScroll')
  if (!scroll || document.documentElement.classList.contains('still')) return
  const bounds = scroll.getBoundingClientRect()
  const cells = new Map<string, Cell>()
  for (const cell of scroll.querySelectorAll<HTMLElement>('.discardSlot')) {
    const box = visibleBox(cell)
    if (!box || midY(box) < bounds.top || midY(box) >= bounds.bottom ||
        midX(box) < bounds.left || midX(box) >= bounds.right) continue
    const tile = copyChoiceTile(cell, box)
    const image = cell.querySelector('img')
    const crop = image ? cropTransform(image, box, tile.hasAttribute('data-full-art')) : undefined
    cells.set(cell.dataset.uid!, { box, tile, crop })
  }
  return { cells, mat: scroll.closest('.arena')!.getBoundingClientRect(), bounds }
}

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
  const { layer, moves, fx } = cardFlight('slipstream')

  function card(parent: Element, side: Side, face: Face | undefined, width: number, cell?: Cell, delay = 0) {
    const el = document.createElement('div')
    el.className = 'slipCard ' + side
    el.style.width = width + 'px'
    const print = cell?.tile.querySelector('img')
    if (print) print.className = 'cardart'
    const image = print ?? previousFace(side, face, art)
    el.append(image)
    parent.append(el)
    if (cell) {
      // Start on the visible part of the actual tile, including the
      // caption and crop. Reveal the full printing as this card lifts.
      const { box, tile } = cell
      const { mat, bounds } = grid!
      const inset = (width / .715 - box.height) / 2
      const top = inset + Math.max(0, mat.top - box.top, bounds.top - box.top)
      const bottom = inset + Math.max(0, box.bottom - mat.bottom, box.bottom - bounds.bottom)
      const left = Math.max(0, bounds.left - box.left)
      const right = Math.max(0, box.right - bounds.right)
      fx(el, [
        { clipPath: `inset(${top}px ${right}px ${bottom}px ${left}px round var(--choice-radius))` },
        { clipPath: 'inset(-12px round var(--choice-radius))' },
      ], 103, delay)
      if (cell.crop) fx(image, [{ transform: cell.crop }, { transform: 'none' }], 103, delay)
      el.append(tile)
      fx(tile, [{ opacity: 1 }, { opacity: 0 }], 68, delay, 'ease-out')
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
    // Read the entire fan before fading any of the real cards back in.
    const own = new Map(before[before.side].hand.map(face => [face.uid, face]))
    const targets = [...arena.querySelectorAll<HTMLElement>('.hand .face[data-uid]')].map(target => {
      const uid = target.dataset.uid!, cell = grid.cells.get(uid)
      const wrap = target.parentElement!
      const face = own.get(uid)
      if (!cell || !face) return { wrap, face }
      const final = target.getBoundingClientRect()
      const angle = parseFloat(wrap.style.getPropertyValue('--angle'))
      const end = pose(midX(final), midY(final), angle, target.offsetWidth / cell.box.width)
      return { wrap, face, flight: { cell, end, wait: 28 + Math.abs(angle) * 4 } }
    })
    for (const { wrap, face, flight } of targets) {
      if (!face) continue
      if (!flight) {
        fx(wrap, [{ opacity: 0 }, { opacity: 1 }], 174, 110)
        continue
      }
      const { cell, end, wait } = flight
      const { box } = cell
      const { el } = card(fan, before.side, face, box.width, cell, wait)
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
      const far = side !== before.side
      const old = origin && visibleBox(far ? table : arena, origin)
      // Hidden hands supply a count and sleeves only. If both compact
      // pile anchors coincide, just pulse the destination.
      const fan = far && handOrigin(positions, side)
      const source = face && grid
        ? { x: midX(grid.bounds), y: Math.min(midY(grid.bounds), grid.mat.bottom - 30) }
        : fan ? { x: midX(fan), y: midY(fan) } : hand
      if (!cell && !old && (i >= 4 || Math.hypot(source.x - pile.x, source.y - pile.y) < 28)) continue
      const box = cell?.box ?? old ?? new DOMRect(source.x - 21, source.y - 29, 42, 58)
      const angle = old && face ? (far ? opponentAngle : handAngle)(cards.indexOf(face), cards.length) : 0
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
    if (!layer.isConnected) table.append(layer)
    const label = pileCaption(layer, pile, msg('{0} +{1}', msg(discardName(side)), group.length))
    label.style.setProperty('--light', color)
    fx(label, [{ opacity: 0 }, { opacity: 1, offset: .15 }, { opacity: 1, offset: .76 }, { opacity: 0 }],
      405, Math.max(0, arrival - 65))
  }
  return clearFlight(layer, moves, table)
}

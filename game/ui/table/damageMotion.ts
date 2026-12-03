import { cards } from '../../catalog.ts'
import type { DamageHit, Face, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { pileDestination } from './pileAnchor.ts'
import { runnerBox } from './runLight.ts'

type Point = { x: number; y: number }
type Loss = { face: Face; box: DOMRect; hit: DamageHit; index: number }
const center = (box: DOMRect): Point => ({ x: midX(box), y: midY(box) })

// The Corp sees which cards were lost, but never the old grip slots.
// A second copy, a redraw, or a card drawn during this resolution may
// share a title. Only animate a matching handle on the previous board.
function visibleLosses(hits: DamageHit[], previous: View, positions: Map<string, DOMRect>, mat: DOMRect) {
  const losses: Loss[] = []
  if (previous.side !== 'runner') return losses
  for (const hit of hits) for (const { uid, id } of hit.lost) {
    const box = uid && positions.get(uid)
    // The next prompt can shorten the mat. A hand with only its title
    // strips showing is still visible, even if the centers fall below it.
    if (!box || midX(box) < mat.left || midX(box) >= mat.right || box.bottom <= mat.top || box.top + 12 >= mat.bottom) continue
    const face = previous.runner.hand.find(f => f.uid === uid && f.id === id)
    if (face) losses.push({ face, box, hit, index: losses.length })
    if (losses.length === 5) return losses
  }
  return losses
}

// Give adjacent losses enough room for separate labels. Keep isolated
// cards over their own slots and leave the rest of the grip undisturbed.
function lift(losses: Loss[], mat: DOMRect) {
  const sorted = [...losses].sort((a, b) => midX(a.box) - midX(b.box))
  const cell = Math.min(160, (mat.width - 12) / sorted.length)
  let left = mat.left + 6
  // Lay out from left to right, then animate in the order of the hits.
  return sorted.map((loss, i) => {
    const { box } = loss
    const right = mat.right - 6 - cell * (sorted.length - i - .5)
    const x = Math.min(right, Math.max(left + cell / 2, midX(box)))
    left = x + cell / 2
    const width = Math.min(box.width * 1.04, cell - 6, mat.height * .47)
    const y = Math.max(mat.top + 48 + width * .7, Math.min(mat.bottom - 6 - width * .7, midY(box) - 39))
    return { ...loss, x, y, width, cell }
  }).sort((a, b) => a.index - b.index)
}

function source(table: Element, hit: DamageHit, last: DamageHit) {
  if (!hit.source) return
  if (hit.sourceUid) {
    const key = CSS.escape(hit.sourceUid)
    const el = table.querySelector(`.arena :is(.face[data-uid="${key}"], .hostTab[data-hosting~="${key}"])`)
    const box = visibleBox(el)
    if (box) return center(box)
  }
  // An operation or an older recording may only give us a name. Start
  // at the matching receipt instead of guessing which copy did damage.
  const label = hit.source === last.source && visibleBox(table.querySelector('.hitRegion .hitLabel'))
  if (label) return { x: midX(label), y: label.bottom }
}

export function animateDamage(hits: DamageHit[], previous: View, view: View, positions: Map<string, DOMRect>, art: Artwork) {
  const table = document.querySelector<HTMLElement>('.table')!
  return afterBoardScroll(table, () => {
    if (table.matches('[data-seek]') || document.querySelector('dialog[open], .pickImpact')) return
    const mat = table.querySelector('.arena')!.getBoundingClientRect()
    const losses = visibleLosses(hits, previous, positions, mat)
    const heap = pileDestination(table, 'runner', mat, 'discard')
    const last = hits.at(-1)!
    const origins = new Map(hits.map(hit => [hit, source(table, hit, last)]))
    const layer = document.createElement('div')
    layer.className = 'shockline'
    layer.setAttribute('aria-hidden', 'true')
    const moves: Animation[] = []
    function fx(el: Element, frames: Keyframe[], ms: number, delay = 0) {
      const move = el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' })
      move.id = 'boardMotion'
      moves.push(move)
      return move
    }
    function part(name: string, at: Point, hit: DamageHit) {
      const el = document.createElement('div')
      el.className = name
      el.dataset.damage = hit.type
      el.style.left = at.x + 'px'
      el.style.top = at.y + 'px'
      layer.append(el)
      return el
    }
    const lit = new Set<string>()
    function strike(hit: DamageHit, target: Point, delay: number) {
      const from = origins.get(hit)
      if (from) {
        const key = from.x + ',' + from.y
        if (!lit.has(key)) {
          lit.add(key)
          fx(part('shockFlare', from, hit), [
            { opacity: 0, scale: .3 }, { opacity: 1, scale: 1, offset: .36 }, { opacity: 0, scale: 1.34 },
          ], 245, delay)
        }
        const wire = part('shockWire', from, hit)
        const dx = target.x - from.x, dy = target.y - from.y
        wire.style.width = Math.hypot(dx, dy) + 'px'
        wire.style.rotate = Math.atan2(dy, dx) + 'rad'
        fx(wire, [
          { opacity: 0, transform: 'scaleX(0)' }, { opacity: 1, offset: .2 },
          { transform: 'scaleX(1)', offset: .44 }, { opacity: .9, offset: .74 }, { opacity: 0, transform: 'scaleX(1)' },
        ], 340, delay + 20)
      }
      return fx(part('shockRing', target, hit), [
        { opacity: 0, scale: .12 }, { opacity: 1, scale: .35, offset: .19 }, { opacity: 0, scale: 1.43 },
      ], 281, delay + 138)
    }

    let end: Animation | undefined
    if (!losses.length) {
      const grip = visibleBox(table.querySelector('.pilot.runner .seatHand')) ??
        visibleBox(table.querySelector('.pilot.runner [data-pile=hand]')) ?? runnerBox(table)
      if (!grip) return
      end = strike(last, center(grip), 0)
    } else for (const { face, box, hit, index, x, y, width, cell } of lift(losses, mat)) {
      const delay = index * 55
      const top = y - width * .7
      strike(hit, { x, y: top + width * .3 }, delay)
      const piece = part('damageLoss', center(box), hit)
      piece.style.width = box.width + 'px'
      piece.append(previousFace('runner', face, art))
      const glow = document.createElement('i')
      piece.append(glow)
      fx(glow, [{ opacity: 0 }, { opacity: 1 }], 65, delay + 100)
      const sign = x < midX(mat) ? -1 : 1
      const startY = Math.min(midY(box), mat.bottom - box.width * .7)
      const pose = (px: number, py: number, angle: number, size: number) =>
        `translate(${px - midX(box)}px, ${py - midY(box)}px) rotate(${angle}deg) scale(${size / box.width})`
      end = fx(piece, [
        { transform: pose(midX(box), startY, 0, box.width), opacity: startY < midY(box) - 24 ? 0 : 1 },
        { transform: pose(midX(box), startY + 5, sign * 5, box.width), opacity: 1, offset: .1, easing: 'cubic-bezier(.14,.8,.25,1)' },
        { transform: pose(x, y, sign * 3, width), offset: .28 },
        { transform: pose(x, y + 4, sign * 3, width), offset: .56, easing: 'cubic-bezier(.56,.03,.6,1)' },
        { opacity: 1, offset: .83 }, { transform: pose(heap.x, heap.y, -12, box.width * .16), opacity: 0 },
      ], 633, delay + 133)
      const label = part('shockTitle', { x, y: top - 6 }, hit)
      label.style.maxWidth = cell - 4 + 'px'
      label.textContent = cards[face.id!].title
      fx(label, [{ opacity: 0 }, { opacity: 1, offset: .22 }, { opacity: 1, offset: .8 }, { opacity: 0 }], 376, delay + 171)
    }
    const count = hits.reduce((n, hit) => n + hit.lost.length, 0)
    if (count && view.runner.discard.length - previous.runner.discard.length === count) {
      const badge = part('shockHeap', {
        x: Math.max(45, Math.min(innerWidth - 45, heap.x)), y: heap.el ? Math.max(18, heap.top - 16) : heap.y,
      }, last)
      badge.textContent = 'Heap +' + count
      end = fx(badge, [
        { opacity: 0, transform: 'translateY(5px)' }, { opacity: 1, transform: 'translateY(-3px)', offset: .23 },
        { opacity: 1, offset: .73 }, { opacity: 0, transform: 'translateY(-10px)' },
      ], 335, losses.length ? 683 + (losses.length - 1) * 55 : 315)
    }
    if (!end) return
    table.append(layer)
    return clearOnInteraction(end, () => {
      layer.remove()
      for (const move of moves) move.cancel()
    })
  })
}

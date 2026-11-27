import type { Face, Side, TrashEvent, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { discardName } from './presentation.ts'
import './trashFlight.css'

type Spot = { x: number; y: number }
const center = (box: DOMRect): Spot => ({ x: midX(box), y: midY(box) })

function destination(table: Element, side: Side, mat: DOMRect) {
  const pile = table.querySelector('.pilot [data-discard="' + side + '"]')
  const archives = side === 'corp' ? table.querySelector('[data-central="archives"]') : null
  for (const el of [archives?.querySelector('.node span'), archives?.querySelector('.sitename'), pile]) {
    const box = visibleBox(el)
    if (box) return { el, ...center(box), top: box.top }
  }
  // Compact seats fold their piles away. Place the label toward the
  // scrolled-away Archives or underneath the Runner's seat.
  const near = archives ?? table.querySelector('.pilot.' + side)!
  const x = Math.max(mat.left + 54, Math.min(mat.right - 54, midX(near.getBoundingClientRect())))
  return { el: undefined, x, y: mat.top + 18, top: mat.top }
}

function origin(table: Element, e: TrashEvent, positions: Map<string, DOMRect>, mat: DOMRect) {
  const old = e.uid && positions.get(e.uid)
  if (old && midX(old) >= mat.left && midX(old) < mat.right && midY(old) >= mat.top && midY(old) < mat.bottom)
    return old
  // Central cards are shown at the server, never at a guessed hand slot.
  const site = e.from && table.querySelector('[data-site="' + CSS.escape(e.from) + '"]')
  const seat = table.querySelector('.pilot.' + e.side)!
  const anchor = (site && (visibleBox(site.querySelector('.node')) ?? visibleBox(site.querySelector('.sitename')))) ||
    (e.zone === 'hand' ? visibleBox(seat.querySelector('.seatHand')) ?? visibleBox(seat.querySelector('[title="Hand"]')) :
      e.zone === 'deck' ? visibleBox(seat.querySelector('.zones > :nth-child(2)')) : undefined)
  if (!anchor) return
  const h = Math.min(160, Math.max(78, anchor.height))
  return new DOMRect(midX(anchor) - h * 5 / 14, midY(anchor) - h / 2, h * 5 / 7, h)
}

function fx(moves: Animation[], el: Element, frames: Keyframe[], ms: number, delay = 0) {
  moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'both' }))
}

// The cut exposes strips of the original artwork. Each strip contracts
// into a spark along the same curve. Only transforms and opacity change
// on the traveling pieces, with no per-frame layout or script.
function fragment(layer: Element, svg: SVGSVGElement, moves: Animation[], box: DOMRect, end: Spot, face?: Face) {
  const card = document.createElement('div')
  card.className = 'fragmentCard'
  Object.assign(card.style, { left: box.left + 'px', top: box.top + 'px', width: box.width + 'px', height: box.height + 'px' })
  const image = previousFace(face)
  if (box.width > box.height) {
    Object.assign(image.style, { width: box.height + 'px', height: box.width + 'px', rotate: '90deg' })
  }
  const sheet = document.createElement('div')
  sheet.append(image)
  card.append(sheet)
  layer.append(card)
  const cut = document.createElement('i')
  card.append(cut)
  fx(moves, sheet, [{ clipPath: 'inset(0)' }, { clipPath: 'inset(100% 0 0)' }], 252, 52)
  fx(moves, cut, [
    { translate: '0 0', opacity: 0 }, { opacity: 1, offset: .11 },
    { opacity: 1, offset: .94 }, { translate: '0 ' + box.height + 'px', opacity: 0 },
  ], 252, 52)

  const x = midX(box), dx = end.x - x
  const bend = Math.min(83, Math.abs(dx) * .22)
  const strips = 12
  for (let i = 0; i < strips; i++) {
    const t = (i + .5) / strips
    const y = box.top + t * box.height, dy = end.y - y
    const curve = bend * (.14 + .45 * t) + Math.sin(9.23 * i) * 12
    const delay = 52 + 21 * i, span = 326 - 5 * i
    const part = sheet.cloneNode(true) as HTMLElement
    part.style.clipPath = `inset(${i * 100 / strips}% 0 ${(strips - i - 1) * 100 / strips}% 0)`
    part.style.transformOrigin = 'center ' + t * 100 + '%'
    card.append(part)
    const spark = document.createElement('b')
    spark.className = 'fragmentSpark'
    spark.style.top = t * 100 + '%'
    spark.style.width = 14 + 9 * (i % 3) + '%'
    card.append(spark)
    const pose = (u: number, roll: number, scale: number) =>
      `translate(${dx * u}px,${dy * u + curve * 4 * u * (1 - u)}px) rotate(${roll}deg) scale(${scale})`
    fx(moves, part, [
      { opacity: 0, transform: pose(0, 0, 1) },
      { opacity: 1, transform: pose(.022, 3, .93), offset: .22 },
      { opacity: 0, transform: pose(.4, 8, .28) },
    ], span * .43, delay)
    fx(moves, spark, Array.from({ length: 15 }, (_, j) => {
      const v = j / 14, u = v * v * (3 - 2 * v)
      const roll = Math.atan2(dy + 4 * curve * (1 - 2 * u), dx) * 180 / Math.PI
      return { transform: pose(u, roll, 1 - .43 * u), opacity: Math.max(0, Math.min(1, 8 * (v - .16), 8 * (1 - v))) }
    }), span, delay)
    if (i % 3 === 2) trace(svg, moves, `M${x} ${y} Q${x + dx / 2} ${y + dy / 2 + 2 * curve} ${end.x} ${end.y}`, delay + 36, span)
  }
}

export function animateTrash(events: TrashEvent[], before: View, after: View, positions: Map<string, DOMRect>) {
  const table = document.querySelector<HTMLElement>('.table')!
  return afterBoardScroll(table, () => {
    const mat = table.querySelector('.arena')!.getBoundingClientRect()
    const layer = document.createElement('div')
    layer.className = 'trashFlight'
    layer.setAttribute('aria-hidden', 'true')
    const svg = document.createElementNS(svgNS, 'svg')
    layer.append(svg)
    const moves: Animation[] = []
    const anchors = [table.querySelector('.arena')!]
    const shown = new Set<string>()
    const old = [...before.rig, ...before.servers.flatMap(s => [...s.root, ...s.ice])]
    for (const side of new Set(events.map(e => e.side))) {
      const end = destination(table, side, mat)
      if (end.el) anchors.push(end.el)
      const batch = events.filter(e => e.side === side)
      for (const e of batch) {
        if (shown.size >= 3) break
        const box = origin(table, e, positions, mat)
        if (!box) continue
        const slot = box.left + ',' + box.top
        if (shown.has(slot)) continue
        shown.add(slot)
        const prior = old.find(f => f.uid === e.uid)
        // A facedown replacement has no ID for the Runner. A paid trash
        // during access, by contrast, can reveal the face to both players.
        const face = e.id && prior?.id === e.id ? prior : { id: e.id, uid: e.uid ?? '' }
        fragment(layer, svg, moves, box, end, face)
        // The centrals may fill the vacated slot when a remote vanishes.
        const gone = e.from && !after.servers.some(s => s.id === e.from)
        const name = gone && before.servers.find(s => s.id === e.from)?.label
        if (name) {
          const label = document.createElement('span')
          label.className = 'trashOrigin'
          label.textContent = name
          label.style.left = midX(box) + 'px'
          label.style.top = Math.max(mat.top + 12, box.top - 14) + 'px'
          layer.append(label)
          fx(moves, label, [{ opacity: 1 }, { opacity: 1, offset: .72 }, { opacity: 0 }], 410)
        }
      }
      const arrival = shown.size ? 500 : 0
      if (end.el) fx(moves, end.el, [
        {}, { color: '#fff1cc', boxShadow: '0 0 20px #c6adff99, inset 0 0 14px #c6adff70', offset: .26 }, {},
      ], 315, arrival)
      const badge = document.createElement('span')
      badge.className = 'trashArrival'
      const delta = after[side].discard.length - before[side].discard.length
      badge.textContent = discardName(side) + (delta === batch.length ? ' +' + delta : '')
      badge.style.left = Math.max(55, Math.min(innerWidth - 55, end.x)) + 'px'
      const belowIcon = end.el?.matches('.node span')
      badge.style.top = (belowIcon ? end.y + 24 : end.el ? Math.max(20, end.top - 14) : end.y) + 'px'
      layer.append(badge)
      const badgeDelay = end.el ? arrival : 0
      fx(moves, badge, [
        { opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, offset: .17 },
        { opacity: 1, offset: .78 }, { opacity: 0, transform: 'translateY(-2px)' },
      ], arrival + 365 - badgeDelay, badgeDelay)
    }
    table.append(layer)
    for (const move of moves) move.id = 'boardMotion'
    return clearOnInteraction(moves.at(-1)!, () => {
      layer.remove()
      for (const move of moves) move.cancel()
    }, ...anchors)
  })
}

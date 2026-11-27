import type { Draw } from './drawFeedback.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { spec } from './presentation.ts'
import './drawMotion.css'

export function markDrawn(draw?: Draw) {
  for (const el of document.querySelectorAll<HTMLElement>('.hand .cardWrap[data-drawn]')) delete el.dataset.drawn
  if (!draw?.cards.size) return
  for (const el of document.querySelectorAll<HTMLElement>('.hand [data-uid]')) {
    if (!draw.cards.has(el.dataset.uid!)) continue
    el.parentElement!.dataset.drawn = ''
    // The flight supplies the flip. Keep the real card upright on landing.
    for (const a of el.querySelector('.cardart')?.getAnimations() ?? []) a.cancel()
  }
}

type Point = { x: number; y: number }
const point = (r: DOMRect): Point => ({ x: midX(r), y: midY(r) })
const place = (p: Point, scale: number, angle = 0) =>
  `translate(${p.x}px,${p.y}px) translate(-50%,-50%) rotate(${angle}deg) scale(${scale})`

// Match the trail and the single card to one continuous curve.
function deal(src: Point, via: Point, dst: Point, size: number, angle: number) {
  const frames = Array.from({ length: 17 }, (_, i) => {
    const t = i / 16, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
    const at = (from: number, middle: number, end: number) =>
      from + (end - from) * u + bow * (middle - (from + end) / 2)
    return {
      offset: t, opacity: Math.min(1, t * 12, (1 - t) * 11),
      transform: place({ x: at(src.x, via.x, dst.x), y: at(src.y, via.y, dst.y) },
        at(.2, 1, size), angle * u - 12 * bow),
    }
  })
  const cx = 2 * via.x - (src.x + dst.x) / 2, cy = 2 * via.y - (src.y + dst.y) / 2
  return { frames, path: `M${src.x} ${src.y} Q${cx} ${cy} ${dst.x} ${dst.y}` }
}

export function animateDraw(draw: Draw) {
  const table = document.querySelector<HTMLElement>('.table')!
  return afterBoardScroll(table, () => fly(table, draw))
}

function fly(table: HTMLElement, draw: Draw) {
  const arena = table.querySelector('.arena')!.getBoundingClientRect()
  const seat = table.querySelector('.pilot.' + draw.side)!
  const central = (name: string) => draw.side === 'corp'
    ? visibleBox(table.querySelector('[data-central="' + name + '"] .node svg')) : undefined
  const deck = central('rd') ?? visibleBox(seat.querySelector('.zones > :nth-child(2)'))
  const count = central('hq') ?? visibleBox(seat.querySelector('.seatHand')) ?? visibleBox(seat.querySelector('[title="Hand"]'))
  const own = draw.cards.size > 0
  if (!own && !count) return
  const spread = draw.count > 1
  const n = Math.min(own ? draw.cards.size : draw.count, 6)
  const width = Math.min(own ? 150 : 68, (arena.width - 12) / n - 6, arena.height / 1.6)
  if (width < 38) return
  const faces = [...draw.cards.values()]
  const targets = Array.from({ length: n }, (_, i) => {
    const face = faces[i]
    const el = face && table.querySelector<HTMLElement>('.hand [data-uid="' + CSS.escape(face.uid) + '"]')
    const box = visibleBox(el)
    return { face, el, box }
  })
  const hand = targets.find(t => t.box)?.box
  // Keep the preview on the mat even when the hand is scrolled away.
  const y = Math.max(arena.top + width * .74, Math.min(arena.bottom - width * .74, hand ? midY(hand) - 18 : midY(arena)))
  const layer = document.createElement('div')
  layer.className = 'drawFlight ' + draw.side
  layer.dataset.mode = spread ? 'spread' : 'deal'
  layer.setAttribute('aria-hidden', 'true')
  layer.style.setProperty('--size', width + 'px')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  table.append(layer)

  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0) {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), fill: 'backwards' }))
  }
  const time = spread ? 665 : 328
  targets.forEach(({ face, el, box }, i) => {
    const stage = { x: midX(arena) + (i - (n - 1) / 2) * (width + 6), y }
    const end = box ?? count
    const dst = end ? point(end) : stage
    const src = deck ? point(deck) : { x: stage.x, y: arena.top + 12 }
    const piece = document.createElement('div')
    const back = previousFace()
    piece.append(back)
    layer.append(piece)
    if (face) {
      const { title, art } = spec(face)!
      const front = document.createElement('div')
      front.className = 'drawFront'
      front.dataset.type = cards[face.id!].type
      front.style.backgroundImage = 'url(' + art + ')'
      piece.append(front)
      const edge = spread ? 113 : 130
      fx(back, [{ opacity: 1 }, { opacity: 1, transform: 'rotateY(-90deg)' }], 70, edge - 70)
      fx(front, [{ transform: 'rotateY(90deg)', easing: 'ease-out' }, { transform: 'rotateY(-6deg)', offset: .8 }, {}], 105, edge)
      if (spread) {
        const label = document.createElement('span')
        label.textContent = title
        front.append(label)
        fx(label, [{ opacity: 1 }, { opacity: 0 }], 126, 472)
      }
      if (el && box) fx(el.parentElement!, [{ opacity: 0 }, { opacity: 1 }], 55, time - 55)
    }
    const angle = el && box ? parseFloat(el.parentElement!.style.getPropertyValue('--angle')) : 0
    const size = el && box ? el.offsetWidth / width : .2
    if (!spread) {
      const bend = Math.min(80, Math.abs(src.x - dst.x) * .26)
      const via = own && !box ? stage : { x: (src.x + dst.x) / 2, y: (src.y + dst.y) / 2 - bend }
      via.y = Math.max(width * .8, via.y)
      const { path, frames } = deal(src, via, dst, size, angle)
      if (deck) trace(svg, moves, path, 0, time)
      fx(piece, frames, time)
      return
    }
    if (deck) trace(svg, moves, `M${src.x} ${src.y} L${stage.x} ${stage.y}`, 0, 268)
    const peak = place(stage, 1)
    fx(piece, [
      { transform: place(src, .2, -14), opacity: 0, easing: 'ease-out' },
      { opacity: 1, offset: .08 },
      { transform: peak, offset: .32 },
      { transform: peak, offset: .73, easing: 'cubic-bezier(.55,0,.28,1)' },
      { opacity: 1, offset: .92 },
      { transform: place(dst, size, angle), opacity: 0 },
    ], time)
  })
  for (const move of moves) move.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    for (const move of moves) move.cancel()
  })
}

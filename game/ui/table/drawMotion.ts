import type { Draw } from './drawFeedback.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, previousFace, svgNS, trace, visibleBox } from './motionElements.ts'
import { spec } from './presentation.ts'
import './drawMotion.css'

export function markHandArrivals(cards: ReadonlySet<string>) {
  for (const el of document.querySelectorAll<HTMLElement>('.hand .cardWrap[data-arrived]')) delete el.dataset.arrived
  if (!cards.size) return
  for (const el of document.querySelectorAll<HTMLElement>('.hand [data-uid]')) {
    if (!cards.has(el.dataset.uid!)) continue
    el.parentElement!.dataset.arrived = ''
    // The flight supplies the flip. Keep the real card upright on landing.
    for (const a of el.querySelector('.cardart')?.getAnimations() ?? []) a.cancel()
  }
  // Make room at the landing site without moving the mat, an active
  // selection or a lesson target. Keep the first new card if some won't fit.
  const row = document.querySelector<HTMLElement>('.hand')
  if (row && row.scrollWidth > row.clientWidth &&
      !row.querySelector('.picked, [data-guide], [data-hint], :focus-visible')) {
    const marked = [...row.querySelectorAll('[data-arrived]')]
    if (!marked.length) return
    const bounds = row.getBoundingClientRect()
    const left = marked[0].getBoundingClientRect().left - bounds.left - 8
    const right = marked.at(-1)!.getBoundingClientRect().right - bounds.right + 8
    row.scrollLeft += Math.min(left, Math.max(0, right))
  }
}

type Point = { x: number; y: number }
const point = (r: DOMRect): Point => ({ x: midX(r), y: midY(r) })
const place = (p: Point, scale: number, angle = 0) =>
  `translate(${p.x}px,${p.y}px) translate(-50%,-50%) rotate(${angle}deg) scale(${scale})`

// Only spread into two rows if the extra height buys larger cards.
// Reserve title space separately so the flight rotates about the card.
function spreadLayout(mat: DOMRect, n: number, center: number) {
  const gap = mat.width / n < 70 ? 6 : 10
  function fit(rows: number) {
    const columns = Math.ceil(n / rows)
    const cell = Math.min(162, (mat.width - 12 - gap * (columns - 1)) / columns)
    const font = Math.max(12, Math.min(20, Math.round(cell * .135)))
    const lines = cell < 56 ? 5 : cell < 88 ? 3 : 2
    const caption = 5 + Math.ceil(font * 1.1 * lines)
    const room = (mat.height - 12 - gap * (rows - 1)) / rows
    const width = Math.floor(Math.min(cell, (room - caption) / 1.4))
    return { rows, columns, cell, font, caption, width }
  }
  let layout = fit(1)
  if (n >= 3 && layout.width < 115) {
    const two = fit(2)
    if (two.width > layout.width) layout = two
  }
  const { rows, columns, cell, font, caption, width } = layout
  const rowHeight = width * 1.4 + caption
  const height = rows * rowHeight + (rows - 1) * gap
  const top = Math.max(mat.top + 6, Math.min(mat.bottom - height - 6, center - height / 2))
  const stages = Array.from({ length: n }, (_, i) => {
    const row = Math.floor(i / columns)
    const count = Math.min(columns, n - row * columns)
    return {
      x: midX(mat) + (i % columns - (count - 1) / 2) * (cell + gap),
      y: top + row * (rowHeight + gap) + width * .7,
    }
  })
  return { width, cell, caption, font, stages, top, height, span: columns * cell + (columns - 1) * gap }
}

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
  const deck = central('rd') ?? visibleBox(seat.querySelector('[data-pile=deck]'))
  const count = central('hq') ?? visibleBox(seat.querySelector('.seatHand')) ?? visibleBox(seat.querySelector('[data-pile=hand]'))
  const own = draw.cards.size > 0
  if (!own && !count) return
  const spread = draw.count > 1
  const n = Math.min(own ? draw.cards.size : draw.count, 6)
  const faces = [...draw.cards.values()]
  const targets = Array.from({ length: n }, (_, i) => {
    const face = faces[i]
    const el = face && table.querySelector<HTMLElement>('.hand [data-uid="' + CSS.escape(face.uid) + '"]')
    const box = visibleBox(el)
    return { face, el, box }
  })
  const hand = targets.find(t => t.box)?.box
  // Keep the preview on the mat even when the hand is scrolled away.
  const center = hand ? midY(hand) - 18 : midY(arena)
  const preview = own && spread ? spreadLayout(arena, n, center) : undefined
  const width = preview?.width ?? Math.min(own ? 150 : 68, (arena.width - 12) / n - 6, arena.height / 1.6)
  if (width < 38) return
  const y = Math.max(arena.top + width * .74, Math.min(arena.bottom - width * .74, center))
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
  const land = preview ? 675 : 485
  const time = spread ? land + 180 : 328
  if (preview) {
    layer.style.setProperty('--caption-width', preview.cell + 'px')
    layer.style.setProperty('--caption-height', preview.caption + 'px')
    layer.style.setProperty('--caption-font', preview.font + 'px')
    const shade = document.createElement('i')
    shade.className = 'spreadShade'
    Object.assign(shade.style, {
      left: midX(arena) - preview.span / 2 + 'px', top: preview.top + 'px',
      width: preview.span + 'px', height: preview.height + 'px',
    })
    layer.prepend(shade)
    fx(shade, [{ opacity: 0 }, { opacity: 1, offset: .24 }, { opacity: 1, offset: .77 }, { opacity: 0 }], time)
  }
  targets.forEach(({ face, el, box }, i) => {
    const stage = preview?.stages[i] ?? { x: midX(arena) + (i - (n - 1) / 2) * (width + 6), y }
    const end = box ?? count
    const dst = end ? point(end) : stage
    const src = deck ? point(deck) : { x: stage.x, y: arena.top + 12 }
    const piece = document.createElement('div')
    const back = previousFace(draw.side)
    piece.append(back)
    layer.append(piece)
    if (face) {
      const { title, art } = spec(face)!
      const front = document.createElement('div')
      front.className = 'drawFront'
      front.style.backgroundImage = 'url(' + art + ')'
      piece.append(front)
      const edge = spread ? 113 : 130
      fx(back, [{ opacity: 1 }, { opacity: 1, transform: 'rotateY(-90deg)' }], 70, edge - 70)
      fx(front, [{ transform: 'rotateY(90deg)', easing: 'ease-out' }, { transform: 'rotateY(-6deg)', offset: .8 }, {}], 105, edge)
      if (preview) {
        const label = document.createElement('span')
        label.className = 'drawCaption'
        label.textContent = title
        piece.append(label)
        fx(label, [
          { opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .88 }, { opacity: 0 },
        ], land - 140, 155)
        const foil = document.createElement('i')
        front.append(foil)
        fx(foil, [{ translate: '-95%' }, { opacity: .72, offset: .38 }, { translate: '95%', opacity: 0 }],
          185, edge + i * 18)
      }
      if (el && box) fx(el.parentElement!, [{ opacity: 0, zIndex: 0 }, { opacity: 1 }], 55, time - 55)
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
      { transform: peak, offset: 213 / time },
      { transform: peak, offset: land / time, easing: 'cubic-bezier(.55,0,.22,1)' },
      { opacity: 1, offset: (time - 42) / time },
      { transform: place(dst, size, angle), opacity: 0 },
    ], time)
  })
  for (const move of moves) move.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    for (const move of moves) move.cancel()
  })
}

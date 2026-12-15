import { msg } from '../../engine/messages.ts'
import { titleMessage } from '../cards/names.ts'
import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight, handLanding, handSlot } from './cardFlight.ts'
import { spreadLayout, spreadShade } from './cardSpread.ts'
import { settledCenter } from './glide.ts'
import { handInset } from './focus.ts'
import type { Draw } from './drawFeedback.ts'
import type { Artwork } from '../cards/artwork.ts'
import { cancelCardFlip, midX, midY, previousFace, svgNS, trace } from './motionElements.ts'
import { prepareFlight, clearFlight } from './motionLifecycle.ts'
import { arrivingBacks, handPose, trackArrivals } from './handOrigins.ts'
import { pileCaption, pileDestination } from './pileAnchor.ts'
import { pileName } from './piles.ts'
import { spec } from './presentation.ts'
import './drawMotion.css'

export function markHandArrivals(cards: ReadonlySet<string>, keepScroll = false) {
  for (const el of document.querySelectorAll<HTMLElement>('[data-opponent-uid]'))
    el.toggleAttribute('data-arrived', cards.has(el.dataset.opponentUid!))
  for (const el of document.querySelectorAll<HTMLElement>('.hand .cardWrap[data-arrived], .opponentFan > span[data-arrived]'))
    delete el.dataset.arrived
  if (!cards.size) return
  const marked = [...document.querySelectorAll<HTMLElement>('.hand [data-uid]')]
    .filter(el => cards.has(el.dataset.uid!)).map(el => el.parentElement!)
  if (!marked.length) return
  for (const wrap of marked) wrap.dataset.arrived = ''
  // The flight supplies the flip. Leave hover and other effects alone.
  for (const wrap of marked) {
    const art = wrap.querySelector('.cardart')
    if (art) cancelCardFlip(art)
  }
  // Make room at the landing site without moving the mat, an active
  // selection or a lesson target. Keep the first new card if some won't fit.
  const row = document.querySelector<HTMLElement>('.hand')
  if (!keepScroll && row && row.scrollWidth > row.clientWidth &&
      !row.querySelector('.picked, [data-guide], [data-hint], :focus-visible')) {
    const bounds = row.getBoundingClientRect()
    const inset = handInset(row)
    const left = marked[0].getBoundingClientRect().left - bounds.left - inset
    const right = marked.at(-1)!.getBoundingClientRect().right - bounds.right + inset
    row.scrollLeft += Math.min(left, Math.max(0, right))
  }
}

type Point = { x: number; y: number }
const place = (p: Point, scale: number, angle = 0) =>
  `translate(${p.x}px,${p.y}px) translate(-50%,-50%) rotate(${angle}deg) scale(${scale})`

// Match the trail and the single card to one continuous curve.
function deal(src: Point, via: Point, dst: Point, size: number, angle: number, start = .2, dock = false) {
  const frames = Array.from({ length: 17 }, (_, i) => {
    const t = i / 16, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
    const at = (from: number, middle: number, end: number) =>
      from + (end - from) * u + bow * (middle - (from + end) / 2)
    return {
      offset: t, opacity: Math.min(1, t * 12, dock ? 1 : (1 - t) * 11),
      transform: place({ x: at(src.x, via.x, dst.x), y: at(src.y, via.y, dst.y) },
        at(start, 1, size), angle * u - 12 * bow),
    }
  })
  const cx = 2 * via.x - (src.x + dst.x) / 2, cy = 2 * via.y - (src.y + dst.y) / 2
  return { frames, path: `M${src.x} ${src.y} Q${cx} ${cy} ${dst.x} ${dst.y}` }
}

type Packet = Point & { width: number; stagger: number; kept: number }

// In a partial redraw, leave the Heist lead and pin in their slots.
export function redrawBacks(fan: Element | undefined, kept: number) {
  return fan && [...fan.querySelectorAll<HTMLElement>('.fanBack')].slice(kept)
}

// A back turns around its bottom edge. Its painted center already
// includes that rotation and the crop at the top of the fan does not.
export function sleeveSlot(el: HTMLElement) {
  const box = el.getBoundingClientRect()
  return { box, angle: handPose(el).angle }
}

export function sleeveLanding(el: HTMLElement) {
  const { box, angle } = sleeveSlot(el)
  return { ...settledCenter(el, box), slot: { el, angle, width: el.offsetWidth } }
}

export function animateDraw(draw: Draw, art: Artwork, delay = 0, from?: Packet) {
  const table = document.querySelector<HTMLElement>('.table')!
  // Opening the first turn can resize and scroll a stacked mat. Measure
  // both hands during the shuffle, once the panel has finished sliding.
  const fold = table.querySelector('.foldFlight .foldCard')?.getAnimations()[0]
  if (fold) {
    const elapsed = () => Number(fold.currentTime) / duration(1)
    return prepareFlight(table, () => fly(table, draw, art, Math.max(0, delay - elapsed()), from),
      () => fold.playState !== 'running' || elapsed() >= 330)
  }
  return prepareFlight(table, () => fly(table, draw, art, delay, from))
}

function fly(table: HTMLElement, draw: Draw, cardArt: Artwork, wait: number, from?: Packet) {
  // A last-click draw can open the discard picker immediately. A floating
  // preview would put different art over its live buttons. Settle the art
  // inside the slots that already light up for the newly drawn cards.
  const far = !table.classList.contains(draw.side)
  const tray = !far && draw.cards.size && table.querySelector('.discardHand')
  if (tray) {
    const moves = [...tray.querySelectorAll<HTMLElement>('.discardSlot')]
      .filter(slot => draw.cards.has(slot.dataset.uid!))
      .map((slot, i) => slot.querySelector('.markDiscard img')!.animate([{ scale: '1.08', opacity: .7 }, {}], {
        duration: duration(245), delay: duration(wait + Math.min(i, 5) * 36), easing: 'ease-out', fill: 'backwards',
      }))
    return clearFlight([], moves, tray)
  }
  const arena = table.querySelector('.arena')!.getBoundingClientRect()
  const src = from ?? pileDestination(table, draw.side, arena, 'deck')
  const count = pileDestination(table, draw.side, arena, 'hand')
  const own = !far && draw.cards.size > 0
  const n = Math.min(draw.cards.size || draw.count, 6)
  const faces = [...draw.cards.values()]
  const backs = far && !faces.length
    ? from ? redrawBacks(count.el, from.kept) : arrivingBacks(table, draw.side, 'draw')
    : undefined
  const targets = Array.from({ length: n }, (_, i) => {
    const back = backs?.[i]
    if (back) return { face: undefined, el: back, end: sleeveLanding(back) }
    const el = faces[i] && handSlot(table, faces[i].uid)
    const end = el && handLanding(el)
    return { face: far && !end ? undefined : faces[i], el, end }
  })
  const hand = targets.find(t => t.end)?.end
  // Deal a fresh opening hand straight into its slots. Keep the named
  // spread when a narrow screen cannot show the whole replacement hand.
  const direct = !!from && targets.every(t => t.end)
  const spread = draw.count > 1 && !direct && !(from && far)
  // Keep the preview on the mat even when the hand is scrolled away.
  const center = hand ? hand.y - 18 : midY(arena)
  let preview = own && spread ? spreadLayout(arena, n, center) : undefined
  // In landscape the two seats can leave less than a card's height on
  // the mat. Let the preview extend upward, clear of the action panel.
  if (preview && preview.width < 54 && arena.top > 8)
    preview = spreadLayout(new DOMRect(arena.x, 8, arena.width, arena.bottom - 8), n, center)
  const width = direct && hand ? hand.slot.width :
    preview?.width ?? Math.min(own ? 150 : 68, (arena.width - 12) / n - 6, arena.height / 1.6)
  if (width < 38) return
  const y = Math.max(arena.top + width * .74, Math.min(arena.bottom - width * .74, center))
  const { layer, moves, fx } = cardFlight('drawFlight ' + draw.side, { wait, fill: 'backwards' })
  layer.dataset.mode = spread ? 'spread' : 'deal'
  layer.style.setProperty('--size', width + 'px')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  // Folded piles can occupy the same point on a phone. Name the draw
  // at the seat instead of sending a sleeve on a zero-length flight.
  if (!hand && !own && Math.hypot(src.x - count.x, src.y - count.y) < 26) {
    table.append(layer)
    const title = msg('{0} → {1} +{2}', msg(pileName(draw.side, 'deck')), msg(pileName(draw.side, 'hand')), draw.count)
    const badge = pileCaption(layer, count, title)
    badge.style.setProperty('--light', 'var(--c)')
    fx(badge, [{ opacity: 0, translate: '-50% -15%' }, { opacity: 1, translate: '-50% -50%', offset: .2 },
      { opacity: 1, offset: .78 }, { opacity: 0 }], 515)
    return clearFlight(layer, moves)
  }
  const land = from ? 384 : preview ? 675 : 485
  const time = spread ? land + 180 : 328
  const gap = from?.stagger ?? 0
  if (backs?.length) {
    layer.dataset.backs = ''
    layer.style.clipPath = 'inset(' + count.top + 'px 0 0)'
    fx(layer, [{ clipPath: 'inset(0px)' }, {}], 150, time - 150)
    // Keep one opaque sleeve on screen right through the handoff.
    // The deal and the hidden destination both release at the same time.
    backs.slice(0, n).forEach((back, i) => fx(back, [{ opacity: 0 }, { opacity: 0 }], time, i * gap))
  }
  if (preview) {
    const shade = spreadShade(layer, arena, preview)
    fx(shade, [{ opacity: 0 }, { opacity: 1, offset: .24 }, { opacity: 1, offset: .77 }, { opacity: 0 }], time + gap * (n - 1))
  }
  const landings = new Map<HTMLElement, HTMLElement>()
  targets.forEach(({ face, el, end }, i) => {
    const stagger = i * gap
    const stage = preview?.stages[i] ?? { x: midX(arena) + (i - (n - 1) / 2) * (width + 6), y }
    const dst = end ?? count
    const piece = document.createElement('div')
    const back = previousFace(draw.side)
    piece.append(back)
    layer.append(piece)
    if (end && el) landings.set(el, piece)
    if (face) {
      const printed = spec(face)!
      const front = document.createElement('div')
      front.className = 'drawFront'
      front.style.backgroundImage = 'url(' + cardArt(printed.art) + ')'
      piece.append(front)
      const edge = (spread ? 113 : 130) + stagger
      fx(back, [{ opacity: 1 }, { opacity: 1, transform: 'rotateY(-90deg)' }], 70, edge - 70)
      fx(front, [{ transform: 'rotateY(90deg)', easing: 'ease-out' }, { transform: 'rotateY(-6deg)', offset: .8 }, {}], 105, edge)
      if (preview) {
        const label = document.createElement('span')
        label.className = 'drawCaption'
        label.textContent = motionText(titleMessage(face))
        piece.append(label)
        fx(label, [
          { opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .88 }, { opacity: 0 },
        ], land - 140, 155 + stagger)
        const foil = document.createElement('i')
        front.append(foil)
        fx(foil, [{ translate: '-95%' }, { opacity: .72, offset: .38 }, { translate: '95%', opacity: 0 }],
          185, edge + i * 18)
      }
      if (el) fx(el.closest('.cardWrap') ?? el, [{ opacity: 0, zIndex: 0 }, { opacity: 1 }], 55, time - 55 + stagger)
    }
    const dock = !!end && !face
    const angle = end?.slot.angle ?? 0
    const size = end ? end.slot.width / width : .2
    if (!spread) {
      const bend = Math.min(80, Math.abs(src.x - dst.x) * .26)
      const via = own && !end ? stage : { x: (src.x + dst.x) / 2, y: (src.y + dst.y) / 2 - bend }
      via.y = Math.max(width * .8, via.y)
      const { path, frames } = deal(src, via, dst, size, angle, from && from.width / width, dock)
      if (!from) trace(svg, moves, path, wait, time)
      fx(piece, frames, time, stagger)
      return
    }
    trace(svg, moves, `M${src.x} ${src.y} L${stage.x} ${stage.y}`, wait + stagger, 268)
    const peak = place(stage, 1)
    fx(piece, [
      { transform: place(src, from ? from.width / width : .2, -14), opacity: 0, easing: 'ease-out' },
      { opacity: 1, offset: .08 },
      { transform: peak, offset: 213 / time },
      { transform: peak, offset: land / time, easing: 'cubic-bezier(.55,0,.22,1)' },
      { opacity: 1, offset: (time - 42) / time },
      { transform: place(dst, size, angle), opacity: dock ? 1 : 0 },
    ], time, stagger)
  })
  table.append(layer)
  // A redraw shares Fold's screen coordinates. WebKit can deliver the
  // prompt's final scroll event after we measured the settled hand.
  return trackArrivals(layer, moves, landings, from || table.querySelector('.foldFlight') ? [table] : [])
}

import type { Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import type { Pull } from './accessHistory.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { installedSelector, midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { hqBackPose, deferHQMix } from './hqFlip.ts'
import { pullEdge } from './hqPulse.ts'
import { handPose, type HandSlot } from './handOrigins.ts'
import { liftEdges } from './handPickup.ts'
import { paintedPose } from './cardPose.ts'
import { settledCenter } from './glide.ts'
import { afterBoardScroll, appendEffect, measureFlightMat, startTogether, trackFlight } from './motionLifecycle.ts'
import './accessFan.css'

export type Borrowed = { card: Pull; slot?: number; at?: Pose; tuck?: Edge }
type Pose = { x: number; y: number; width: number; angle: number }
type Edge = { side: boolean; dir: number; seam: number }
const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n))
const pose = (x: number, y: number, width: number, angle = 0): Pose => ({ x, y, width, angle })
const transform = ({ x, y, width, angle }: Pose) =>
  'translate(' + x + 'px,' + y + 'px) rotate(' + angle + 'deg) scale(' + width / 200 + ')'

// Sample the wrist arc once. The compositor interpolates transforms
// without a layout read, an animated shadow or a JS callback per frame.
function arc(a: Pose, b: Pose, bow: Pose, start = 0, end = 1): Keyframe[] {
  return Array.from({ length: 15 }, (_, i) => {
    const t = i / 14, k = t * t * (3 - 2 * t)
    const value = (field: keyof Pose) => a[field] + (b[field] - a[field]) * k + 4 * k * (1 - k) * bow[field]
    return { offset: start + (end - start) * t,
      transform: transform(pose(value('x'), value('y'), value('width'), value('angle'))) }
  })
}

export const handSlots = (table: Element) => [...table.querySelectorAll<HTMLElement>(
  '.opponentHand[data-private-hq] .opponentFan > span, .opponentHand[data-private-hq] > button:not(.opponentFan)')]
export function sourceSlot(table: Element, card: Pull) {
  if (card.zone === 'installed') return table.querySelector<HTMLElement>('.roots ' + installedSelector(card.focus.uid))
  if (card.zone === 'hand') return table.querySelector<HTMLElement>('.opponentHand [data-opponent-uid="' + CSS.escape(card.focus.uid) + '"]')
}
function central(table: Element, card: Pull) {
  const site = table.querySelector('[data-site="' + CSS.escape(card.from ?? '') + '"]')
  return visibleBox(site?.querySelector('.node svg')) ?? visibleBox(site?.querySelector('.sitename'))
}
function clip(layer: HTMLElement, mat: DOMRect, hand: boolean, tuck?: Edge) {
  const left = tuck?.side && tuck.dir < 0 ? tuck.seam : mat.left
  const right = tuck?.side && tuck.dir > 0 ? tuck.seam : mat.right
  const bottom = tuck && !tuck.side ? tuck.seam : mat.bottom
  layer.style.clipPath = `inset(${hand ? 0 : mat.top}px ${innerWidth - right}px ${innerHeight - bottom}px ${left}px)`
}

type Layout = {
  mode: 'wide' | 'corner' | 'low' | 'compact'
  end: Pose
  peak: Pose
  prior?: (depth: number) => Pose
  tuck?: Edge
  pause?: Pose
}

// The same pull can land above a stacked decision or beside a sidebar.
// Measure the shared edge, excluding the toolbar, safe area and hinge.
function tuckLayout(table: Element, mat: DOMRect, dir: number, count: number, peak: Pose): Layout | undefined {
  const task = table.querySelector('.desk .task[data-accessing]')?.getBoundingClientRect()
  if (!task?.width || !task.height) return
  const side = task.left >= mat.right - 1 || task.right <= mat.left + 1
  if (!side && task.top < mat.bottom - 1) return
  const lo = side ? Math.max(task.top, mat.top) : Math.max(task.left, mat.left)
  const hi = side ? Math.min(task.bottom, mat.bottom) : Math.min(task.right, mat.right)
  const span = hi - lo
  if (span < 94 || mat.height < 90) return
  // Bridge the ordinary gutter so the paper meets the panel. A physical
  // hinge or an intervening reader leaves the clip on the mat's own edge.
  const edge = side ? (dir > 0 ? mat.right : mat.left) : mat.bottom
  const panel = side ? (dir > 0 ? task.left : task.right) : task.top
  const seam = Math.abs(panel - edge) <= 14 ? panel : edge
  const tuck = { side, dir, seam }
  const depth = Math.min(2, count - 1)
  // Tilt around the print's center while keeping the requested sliver
  // visible. The extra half extent on a rotated card stays under the desk.
  const place = (along: number, width: number, angle: number, visible: number) => {
    const rad = angle * Math.PI / 180
    const under = width * ((side ? .5 : .7) * Math.cos(rad) + (side ? .7 : .5) * Math.abs(Math.sin(rad))) - visible
    return side ? pose(seam + dir * under, along, width, angle) : pose(along, seam + under, width, angle)
  }
  // Short landscape has no spare lane beside the centrals. On a stacked
  // board use the open corner only if the rig and Grip leave it free.
  let w = side ? Math.min(97, span * .48, mat.width * .24) : Math.min(91, mat.width * .18, span * .29, mat.height * .375)
  if (side && mat.height < 300) w = 0
  if (w >= 52) {
    for (const el of table.querySelectorAll('.rig [data-uid], .hand [data-uid]')) {
      const box = el.getBoundingClientRect()
      if (!box.width || box.top >= mat.bottom || box.bottom <= mat.top) continue
      if (side ? box.top > lo + w * 2 || box.bottom < lo : box.bottom < seam - w * 1.24) continue
      const free = dir > 0 ? (side ? seam : hi) - box.right : box.left - (side ? seam : lo)
      w = Math.min(w, (free - 3) / (side ? .78 : 1.32))
      if (w < 52) break
    }
  }
  if (w >= 52) {
    const at = (d: number) => side
      ? place(lo + w * (.78 + .218 * (depth - d)), w, dir * (2.5 + 4.5 * d), w * (.68 - .036 * d))
      : place((dir > 0 ? hi : lo) - dir * w * (.627 + .047 * d), w, dir * (4 - 5.8 * d), w * (.70 + .214 * d))
    return { mode: 'corner', peak, tuck, end: at(0), prior: at }
  }
  w = side ? Math.min(88, span / 2.75) : Math.min(116, span * .285, mat.height * .52)
  const at = (d: number, reveal = false) => {
    const offset = depth / 2 - d
    const along = (hi + lo) / 2 + offset * w * (side ? .612 : .757)
    return place(along, w, offset * (side ? -2.5 * dir : 4), w * (reveal ? .65 : d ? .23 : .34))
  }
  return { mode: 'low', peak, tuck, end: at(0), prior: at, pause: at(0, true) }
}

// Always prefer a full fan in free space beside the rig or above the Grip.
export function fanSpace(table: Element, count: number) {
  const arena = table.querySelector<HTMLElement>('.arena')!
  const stage = measureFlightMat(arena), mat = stage.box
  const desk = table.querySelector('.desk')?.getBoundingClientRect()
  const rig = table.querySelector('.rig')?.getBoundingClientRect()
  const right = !desk || (Math.abs(midX(desk) - midX(mat)) < 1
    ? document.documentElement.dataset.actionHand !== 'left' : midX(desk) > midX(mat))
  const dir = right ? 1 : -1
  const height = rig && Math.min(innerHeight, mat.bottom) - Math.max(mat.top, rig.top)
  if (rig && height && height > 185 && mat.width >= 570 && !stage.scrolled) {
    const clear = (box: DOMRect) => right ? mat.right - box.right : box.left - mat.left
    let beside = mat.width / 2
    for (const el of table.querySelectorAll('.rig [data-uid]')) {
      const box = el.getBoundingClientRect()
      if (box.width) beside = Math.min(beside, clear(box))
      if (beside < 162) break
    }
    if (beside >= 162) {
      let free = beside, bottom = mat.bottom
      for (const el of table.querySelectorAll('.hand [data-uid]')) {
        const box = el.getBoundingClientRect()
        if (!box.width) continue
        free = Math.min(free, clear(box))
        bottom = Math.min(bottom, box.top)
      }
      // A full Grip may reach the edge even when a smaller fan fits
      // above it. Include the two tilted cards in both clearances.
      const top = Math.max(mat.top, table.querySelector('.serverrow')?.getBoundingClientRect().bottom ?? rig.top)
      const width = (gap: number, floor: number) => Math.min(182, (gap - 14) / 1.49, (floor - top - 8) / 1.74)
      const above = width(beside, bottom), full = width(free, mat.bottom)
      const w = Math.max(above, full)
      if (w >= 98) {
        const x = right ? mat.right - 11 - w * .51 : mat.left + 11 + w * .51
        const y = clamp(midY(rig), top + 4 + 1.04 * w, (above > full ? bottom : mat.bottom) - 4 - .70 * w)
        const layout: Layout = {
          mode: 'wide', end: pose(x, y, w),
          peak: pose(x - dir * 21, y - 34, Math.min(200, w * 1.21), -dir * 2),
          prior: d => pose(x - dir * w * (.125 + .172 * d), y - w * (.125 + .131 * d), w * .79, -dir * 5 * d),
        }
        return { stage, dir, layout }
      }
    }
  }
  const peak = pose(midX(mat), midY(mat), Math.min(175, mat.width * .4, mat.height * .55))
  const layout: Layout = tuckLayout(table, mat, dir, count, peak) ?? { mode: 'compact', peak, end: peak }
  return { stage, dir, layout }
}
type Space = ReturnType<typeof fanSpace>

function printing(batch: CardFlight, card: Pull, art: Artwork, end: Pose, prior = false) {
  const el = document.createElement('div')
  el.className = 'accessPrint'
  el.dataset.index = String(card.index)
  el.style.transform = transform(end)
  const rotor = document.createElement('div')
  rotor.className = 'accessRotor'
  const face = previousFace('corp', { ...card.focus, facedown: false }, art)
  rotor.append(face)
  if (prior) el.classList.add('accessPrior')
  else {
    const reverse = document.createElement('span')
    reverse.className = 'accessBack'
    reverse.append(previousFace('corp'))
    rotor.append(reverse)
  }
  el.append(rotor)
  batch.layer.append(el)
  return { el, rotor, face }
}

export function paintFan(table: Element, cards: Borrowed[], space: Space, art: Artwork,
  options: { motion: boolean; known: boolean; choice?: DOMRect; pace: number }) {
  const { stage, layout, dir } = space, { motion, known, choice, pace } = options
  const { end, peak, prior, pause, tuck } = layout
  const batch = cardFlight('accessFan')
  const current = cards.at(-1)!, card = current.card
  const slot = sourceSlot(table, card), box = slot && visibleBox(slot)
  const hq = box && slot?.querySelector('.hqFace') && slot
  const start = choice ?? box ?? central(table, card)
  const src = hq ? hqBackPose(hq) : start ?
    pose(midX(start), midY(start), choice || box ? Math.min(start.width, start.height * .715) : 31) :
    pose(midX(stage.box), stage.box.top + 20, 28)
  clip(batch.layer, stage.box, !!hq, tuck)
  batch.layer.dataset.side = dir > 0 ? 'right' : 'left'
  for (let i = 0; prior && i < cards.length - 1; i++) {
    const held = cards[i], d = Math.min(2, cards.length - 1 - i)
    const at = prior(d)
    held.tuck = tuck
    // Older pulls sit under the second card. Keep their return slots
    // without building or painting an ever wider stack.
    if (i < cards.length - 3) { held.at = at; continue }
    const { el } = printing(batch, held.card, art, at, true)
    if (!tuck && i && d === 2) el.dataset.more = '+' + i
    if (motion && held.at) batch.fx(el, [{ transform: transform(held.at) }, { transform: transform(at) }], 166 * pace, 0, 'ease-out')
    held.at = at
  }
  const { el, rotor, face } = printing(batch, card, art, end)
  if (table.querySelector('.accessFace[data-type=agenda]')) el.classList.add('accessPrize')
  current.at = prior ? end : undefined
  current.tuck = tuck
  // Start turning during the HQ lift. The same edge opens the decision
  // on every server, leaving the longer trip from the hand free to finish.
  if (motion) {
    const ms = pause ? 721 : tuck ? 478 : 446
    const lift = hq ? pose(midX(box!), midY(box!) + src.width * .23, src.width * 1.23, src.angle - dir * 4) : src
    const bow = pose(dir * peak.width * .30, 0, peak.width * .13, dir * (hq ? 12 : -12))
    const frames = arc(lift, peak, bow, (hq ? 66 : 0) / ms, (hq ? 322 : 271) / ms)
    if (hq) frames.unshift({ transform: transform(src), offset: 0, easing: 'ease-in-out' })
    frames.at(-1)!.easing = 'ease-in-out'
    if (pause) frames.push({ transform: transform(pause), offset: 464 / ms },
      { transform: transform(pause), offset: 542 / ms, easing: 'ease-in-out' })
    frames.push({ transform: transform(end), offset: 1 })
    batch.fx(el, frames, ms * pace)
    const turn = (y: number, x = 0) => 'perspective(700px) rotateX(' + x + 'deg) rotateY(' + y + 'deg)'
    const half = 87
    batch.fx(rotor, [
      { transform: turn(known ? 0 : -180), easing: 'ease-in' },
      { transform: turn(known ? -12 : -90, 10), offset: 1 / 3, easing: 'ease-out' },
      { transform: turn(7), offset: 2 / 3, easing: 'ease-in-out' }, { transform: turn(0) },
    ], 3 * half * pace, (pullEdge - half) * pace)
    if (!prior) batch.fx(el, [{ opacity: 1 }, { opacity: 0 }], 107 * pace, (ms - 107) * pace)
  }
  appendEffect(table, batch.layer)
  function sample(): HandSlot | undefined {
    const p = paintedPose(el)
    if (!p.width || p.opacity < .35) return
    const m = new DOMMatrix(getComputedStyle(rotor).transform)
    const turn = Math.atan2(m.m31, m.m11) * 180 / Math.PI
    return { ...p, surface: face, back: false, clip: tuck ? batch.layer.style.clipPath : 'inset(0px)', turn: clamp(turn, -90, 90) }
  }
  // Use the actual face for the edge cue. The front cannot bleed through
  // the sleeve before the panel reveals the same card.
  const edge = motion && !known && batch.fx(face, [{ opacity: 0 }, { opacity: 1 }], pullEdge * pace, 0, 'steps(1, end)')
  return { batch, sample, edge }
}

const scoreLead = 500

export function returnCards(table: HTMLElement, held: Borrowed[], art: Artwork, score: boolean, hold?: HTMLElement) {
  // A new score row can scroll the mat as the decision closes. Keep the
  // unclaimed prints at the old seam until R&D has a stable destination.
  if (hold && held.every(c => c.card.zone === 'deck')) {
    const arena = table.querySelector<HTMLElement>('.arena')!
    const far = arena.querySelector('.opponentHand')
    // On a scrolled mat Auto can still remove the far hand. Give it
    // the usual scoring lead at most, checking the scroll offset once.
    let until: number | undefined
    const ready = () => {
      if (!far?.isConnected) return true
      until ??= arena.scrollTop ? performance.now() + duration(scoreLead) : 0
      return performance.now() >= until
    }
    for (const el of hold.querySelectorAll<HTMLElement>('.accessPrint'))
      if (!held.some(c => c.card.index === Number(el.dataset.index))) el.remove()
    return afterBoardScroll(arena, () => flyBack(table, held, art, score), { hold, cancelOnReframe: true, ready })
  }
  return flyBack(table, held, art, score)
}

function flyBack(table: HTMLElement, held: Borrowed[], art: Artwork, score: boolean) {
  const arena = table.querySelector<HTMLElement>('.arena')!
  const stage = measureFlightMat(arena), mat = stage.box, hand = handSlots(table)
  const batch = cardFlight('accessFan accessReturn')
  const slots: HTMLElement[] = []
  let handTime = 0
  // Last off R&D is first back. HQ targets anonymous presentation slots.
  for (const [i, { card, slot, at, tuck }] of held.slice().reverse().entries()) {
    const back = slot === undefined ? undefined : hand[slot]
    if (i >= 6 && card.zone === 'deck') continue // the trailing packet shares the same destination
    const target = card.zone === 'installed' ? sourceSlot(table, card) : back?.matches('.fanBack') ? back : undefined
    const box = target?.getBoundingClientRect() ?? central(table, card)
    if (!box?.width) continue
    const to = target ? { ...settledCenter(target, box), ...handPose(target) } : pose(midX(box), midY(box), 27)
    const w = Math.min(84, mat.width * .22, mat.height * .46)
    const from = at ?? pose(mat.right - w * (1.08 + .17 * i), midY(mat) + mat.height * .17, w)
    const { el, rotor } = printing(batch, card, art, to)
    el.style.zIndex = String(held.length - i)
    const wait = (score && !at ? scoreLead : 0) + Math.min(72, 210 / Math.max(1, held.length - 1)) * i, ms = 390
    // The decision can shrink before the first return frame. Keep each
    // card tucked through its own stagger, then lift the old edge away.
    if (tuck) {
      const { side, dir, seam } = tuck
      const gap = side ? (dir > 0 ? mat.right - seam : seam - mat.left) : mat.bottom - seam
      if (gap > 0) {
        const offset = side ? (dir > 0 ? seam - innerWidth : seam) : seam - innerHeight
        const mask = liftEdges(batch, side ? 'X' : 'Y', [offset, -offset], wait)
        mask.parentElement!.style.zIndex = el.style.zIndex
        mask.append(el)
      }
    }
    const bend = from.x >= midX(mat) ? 1 : -1
    batch.fx(el, arc(from, to, pose(bend * from.width * .41, -from.width * .38, 0, bend * 14)), ms, wait)
    batch.fx(el, [{ opacity: at ? 1 : 0 }, { opacity: 1, offset: .16 },
      { opacity: 1, offset: target ? .999 : .88 }, { opacity: 0 }], ms, wait)
    if (!card.focus.rezzed) batch.fx(rotor, [{ transform: 'perspective(700px) rotateY(0)' },
      { transform: 'perspective(700px) rotateY(-180deg)' }], 240, wait + 60, 'ease-in-out')
    if (target) {
      slots.push(target)
      if (back) handTime = wait + ms
      const printing = target.querySelector('.cardart, .cardback') ?? target
      batch.fx(printing, [{ opacity: 0 }, { opacity: 0, offset: .999 }, { opacity: 1 }], ms, wait)
    }
  }
  if (!batch.moves.length) return
  clip(batch.layer, mat, handTime > 0)
  if (handTime) deferHQMix(table.querySelector('.opponentHand')!, handTime)
  appendEffect(table, batch.layer)
  startTogether(batch.moves)
  return trackFlight(batch.moves, () => batch.layer.remove(), [stage, ...slots], { input: 'finish' })
}

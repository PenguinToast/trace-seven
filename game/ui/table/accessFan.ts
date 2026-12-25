import type { Artwork } from '../cards/artwork.ts'
import type { Pull } from './accessHistory.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { hqBackPose, deferHQMix } from './hqFlip.ts'
import { pullEdge } from './hqPulse.ts'
import { handPose, type HandSlot } from './handOrigins.ts'
import { paintedPose } from './cardPose.ts'
import { settledCenter } from './glide.ts'
import { appendEffect, measureFlightMat, startTogether, trackFlight } from './motionLifecycle.ts'
import './accessFan.css'

export type Borrowed = { card: Pull; slot?: number; at?: Pose }
type Pose = { x: number; y: number; width: number; angle: number }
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
  const uid = CSS.escape(card.focus.uid)
  if (card.zone === 'installed') return table.querySelector<HTMLElement>('.roots .face[data-uid="' + uid + '"]')
  if (card.zone === 'hand') return table.querySelector<HTMLElement>('.opponentHand [data-opponent-uid="' + uid + '"]')
}
function central(table: Element, card: Pull) {
  const site = table.querySelector('[data-site="' + CSS.escape(card.from ?? '') + '"]')
  return visibleBox(site?.querySelector('.node svg')) ?? visibleBox(site?.querySelector('.sitename'))
}
function clip(layer: HTMLElement, mat: DOMRect, hand: boolean) {
  layer.style.clipPath = 'inset(' + (hand ? 0 : mat.top) + 'px ' + (innerWidth - mat.right) +
    'px ' + (innerHeight - mat.bottom) + 'px ' + mat.left + 'px)'
}

// Reserve empty mat beside the rig, on the decision side if it fits.
// Crowded and stacked boards use the existing receipt after a short reveal.
export function fanSpace(table: Element) {
  const arena = table.querySelector<HTMLElement>('.arena')!
  const stage = measureFlightMat(arena), mat = stage.box
  const desk = table.querySelector('.desk')?.getBoundingClientRect()
  const rig = table.querySelector('.rig')?.getBoundingClientRect()
  const right = !desk || midX(desk) >= midX(mat)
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
        return { stage, dir, wide: true, end: pose(x, y, w) }
      }
    }
  }
  return { stage, dir, wide: false, end: pose(midX(mat), midY(mat), Math.min(175, mat.width * .4, mat.height * .55)) }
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
  const { stage, end, wide, dir } = space, { motion, known, choice, pace } = options
  const batch = cardFlight('accessFan')
  const current = cards.at(-1)!, card = current.card
  const slot = sourceSlot(table, card), box = slot && visibleBox(slot)
  const hq = box && slot?.querySelector('.hqFace') && slot
  const start = choice ?? box ?? central(table, card)
  const src = hq ? hqBackPose(hq) : start ?
    pose(midX(start), midY(start), choice || box ? Math.min(start.width, start.height * .715) : 31) :
    pose(midX(stage.box), stage.box.top + 20, 28)
  clip(batch.layer, stage.box, !!hq)
  batch.layer.dataset.side = dir > 0 ? 'right' : 'left'
  for (let i = 0; wide && i < cards.length - 1; i++) {
    const held = cards[i], d = Math.min(2, cards.length - 1 - i), w = end.width
    const at = pose(end.x - dir * w * (.125 + .172 * d), end.y - w * (.125 + .131 * d), w * .79, -dir * 5 * d)
    // Older pulls sit under the second card. Keep their return slots
    // without building or painting an ever wider stack.
    if (i < cards.length - 3) { held.at = at; continue }
    const { el } = printing(batch, held.card, art, at, true)
    if (i && d === 2) el.dataset.more = '+' + i
    if (motion && held.at) batch.fx(el, [{ transform: transform(held.at) }, { transform: transform(at) }], 166 * pace, 0, 'ease-out')
    held.at = at
  }
  const { el, rotor, face } = printing(batch, card, art, end)
  if (table.querySelector('.accessFace[data-type=agenda]')) el.classList.add('accessPrize')
  current.at = wide ? end : undefined
  // Start turning during the HQ lift. The same edge opens the decision
  // on every server, leaving the longer trip from the hand free to finish.
  const ms = 446
  if (motion) {
    const peak = wide ? pose(end.x - dir * 21, end.y - 34, Math.min(200, end.width * 1.21), -dir * 2) : end
    const lift = hq ? pose(midX(box!), midY(box!) + src.width * .23, src.width * 1.23, src.angle - dir * 4) : src
    const bow = pose(dir * peak.width * .30, 0, peak.width * .13, dir * (hq ? 12 : -12))
    const frames = arc(lift, peak, bow, (hq ? 66 : 0) / ms, (hq ? 322 : 271) / ms)
    if (hq) frames.unshift({ transform: transform(src), offset: 0, easing: 'ease-in-out' })
    frames.at(-1)!.easing = 'ease-in-out'
    frames.push({ transform: transform(end), offset: 1 })
    batch.fx(el, frames, ms * pace)
    const turn = (y: number, x = 0) => 'perspective(700px) rotateX(' + x + 'deg) rotateY(' + y + 'deg)'
    const half = 87
    batch.fx(rotor, [
      { transform: turn(known ? 0 : -180), easing: 'ease-in' },
      { transform: turn(known ? -12 : -90, 10), offset: 1 / 3, easing: 'ease-out' },
      { transform: turn(7), offset: 2 / 3, easing: 'ease-in-out' }, { transform: turn(0) },
    ], 3 * half * pace, (pullEdge - half) * pace)
    if (!wide) batch.fx(el, [{ opacity: 1 }, { opacity: 0 }], 107 * pace, (ms - 107) * pace)
  }
  appendEffect(table, batch.layer)
  function sample(): HandSlot | undefined {
    const p = paintedPose(el)
    if (!p.width || p.opacity < .35) return
    const m = new DOMMatrix(getComputedStyle(rotor).transform)
    const turn = Math.atan2(m.m31, m.m11) * 180 / Math.PI
    return { ...p, surface: face, back: false, clip: 'inset(0px)', turn: clamp(turn, -90, 90) }
  }
  return { batch, sample, edge: pullEdge * pace }
}

export function returnCards(table: HTMLElement, held: Borrowed[], art: Artwork, score: boolean) {
  const arena = table.querySelector<HTMLElement>('.arena')!
  const stage = measureFlightMat(arena), mat = stage.box, hand = handSlots(table)
  const batch = cardFlight('accessFan accessReturn')
  const slots: HTMLElement[] = []
  let handTime = 0
  // Last off R&D is first back. HQ targets anonymous presentation slots.
  for (const [i, { card, slot, at }] of held.slice().reverse().entries()) {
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
    const wait = (score && !at ? 500 : 0) + Math.min(72, 210 / Math.max(1, held.length - 1)) * i, ms = 390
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

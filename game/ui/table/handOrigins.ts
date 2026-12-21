import type { Side, View } from '../../types.ts'
import { rival } from '../../protocol.ts'
import { settledBox } from './glide.ts'
import { dockedHandBounds, midX, visibleBox } from './motionElements.ts'
import { planSleeves } from './sleeveMotion.ts'
import { paintedPose, smallCard } from './cardPose.ts'
import { trackFlight } from './motionLifecycle.ts'

export function opponentAnchor(table: Element, side: Side) {
  const fan = table.querySelector('.opponentHand[data-side="' + side + '"]')
  const el = fan?.querySelector('.opponentFan') ?? fan
  const box = visibleBox(el)
  if (el && box) return { el, box }
}

const fanKey = (side: Side) => 'opponent-hand/' + side
// A bounding box includes rotation and only the clickable part of an
// edge card. Keep the printed width and tilt with that frame's position.
export type HandSlot = ReturnType<typeof handPose> & {
  box: DOMRect; surface: HTMLElement; back: boolean
  clip: { top: number; bottom: number } | string
  turn?: number // Degrees around the printing's vertical axis, if caught mid-flip.
}
const fanPose = new WeakMap<DOMRect, HandSlot>()
const sleeves = new WeakMap<DOMRect, HandSlot[]>()

// Hover, focus and selection can level a card partway through a tilt.
// Read the painted angle instead of the fan's resting angle.
export function handPose(card: HTMLElement) {
  const style = getComputedStyle(card.closest('.cardWrap') ?? card)
  const scale = parseFloat(style.scale) || 1
  const matrix = new DOMMatrix(style.transform === 'none' ? undefined : style.transform)
  const angle = Math.atan2(matrix.b, matrix.a) * 180 / Math.PI
  return { angle, width: card.offsetWidth * scale, strip: card.offsetHeight * scale }
}

// A new prompt can shorten the mat enough to hide a previously visible
// hand. Decide visibility in the frame the card actually leaves.
export function previousHandSlot(positions: Map<string, DOMRect>, uid: string) {
  const box = positions.get(uid)
  return box && fanPose.get(box)
}

// A drag can scroll the hand completely off a short mat. Its face is
// still painted at the drop, even when no original fan slot is visible.
export function droppedHandSlot(table: Element, uid: string, box: DOMRect): HandSlot | undefined {
  const surface = table.querySelector<HTMLElement>('.hand [data-uid="' + CSS.escape(uid) + '"] img.cardart')
  if (surface) return { surface, box, back: false, width: box.width, strip: box.height, angle: 0, clip: 'inset(0px)' }
}

export function rememberPose(positions: Map<string, DOMRect>, uid: string, slot: HandSlot) {
  positions.set(uid, slot.box)
  fanPose.set(slot.box, slot)
  return slot
}

// Key a landing by its rendered art, including anonymous backs. No
// hidden card identity or guessed association with the draw is needed.
const arriving = new Map<HTMLElement, HTMLElement>()
export function trackArrivals(layer: Element, moves: Animation[], targets: Map<HTMLElement, HTMLElement>, anchors: Element[] = []) {
  const landing = [...targets].flatMap(([card, carrier]) => {
    const surface = card.querySelector<HTMLElement>('img, .cardback')
    if (!surface) return []
    arriving.set(surface, carrier)
    const row = card.closest('.hand, .opponentHand')!
    const count = () => row.querySelectorAll('[data-uid], [data-opponent-uid], .fanBack').length
    const slots = count()
    return [{ surface, carrier, valid: () => surface.isConnected && count() === slots }]
  })
  return trackFlight(moves, () => {
    for (const { surface, carrier } of landing) if (arriving.get(surface) === carrier) arriving.delete(surface)
    layer.remove()
  }, anchors, { input: 'finish', advance: () => layer.isConnected && landing.every(slot => slot.valid()) })
}

// A remote play or a fast replay step can remove a card before the
// deal docks. Transfer its current pose to the outgoing slot first.
export function rememberArrivals(positions: Map<string, DOMRect>) {
  if (!arriving.size) return
  function sample(slot: HandSlot) {
    const carrier = arriving.get(slot.surface)
    if (!carrier?.isConnected) return slot
    const { opacity, ...pose } = paintedPose(carrier)
    if (!opacity || !pose.width) return slot
    const mask = carrier.closest('.drawFlight[data-backs], .recallMask, .trashLift')
    const clip = mask && getComputedStyle(mask).clipPath
    return { ...slot, ...pose, clip: clip && clip !== 'none' ? clip : 'inset(0px)' }
  }
  for (const [uid, box] of positions) {
    const slot = fanPose.get(box)
    if (slot && !slot.surface.isConnected && arriving.has(slot.surface)) rememberPose(positions, uid, sample(slot))
    const backs = sleeves.get(box)
    if (backs) sleeves.set(box, backs.map(sample))
  }
}

// Reserve each departing back once. The old rectangle belongs to this
// revision only, so simultaneous plays, costs and draws share one plan.
export function prepareSleeves(positions: Map<string, DOMRect>, side: Side,
  before: number, after: number, draws: number, returns: number, key: string) {
  const fan = positions.get(fanKey(side))
  const backs = fan && sleeves.get(fan)
  const plan = planSleeves(backs?.length ?? 0, before, after, draws, returns, key)
  if (fan && backs) sleeves.set(fan, plan.leaving.map(i => backs[i]))
  return plan
}

export function takeHandSlot(positions: Map<string, DOMRect>, side: Side, uid?: string) {
  const fan = positions.get(fanKey(side))
  const backs = fan && sleeves.get(fan)
  return backs ? backs.shift() : uid ? previousHandSlot(positions, uid) : undefined
}

export function departingSleeves(positions: Map<string, DOMRect>, side: Side, lost: number) {
  const fan = positions.get(fanKey(side))
  return (fan && sleeves.get(fan)?.splice(0, Math.min(5, lost))) ?? []
}

export function arrivingBacks(table: Element, side: Side, kind: 'draw' | 'transfer' = 'transfer') {
  const fan = opponentAnchor(table, side)
  return fan ? [...fan.el.querySelectorAll<HTMLElement>('.fanBack[data-arrived="' + kind + '"]')] : []
}

function rememberSlot(card: HTMLElement, box: DOMRect, top: number, bottom: number): HandSlot {
  const surface = card.querySelector<HTMLElement>('img, .cardback')!
  const clip = { top: Math.max(0, top), bottom: Math.max(0, innerHeight - bottom) }
  return { box, surface, clip, back: surface.matches('.cardback'), ...handPose(card) }
}

export function rememberHandCard(card: HTMLElement, mat: DOMRect, positions: Map<string, DOMRect>) {
  const slot = settledBox(card, card.getBoundingClientRect())
  positions.set(card.dataset.uid!, slot)
  // The lower fan can show only the title strips above a decision panel.
  if (slot.width && midX(slot) >= mat.left && midX(slot) < mat.right &&
      slot.bottom > mat.top && slot.top + 12 < mat.bottom)
    fanPose.set(slot, rememberSlot(card, slot, mat.top, mat.bottom))
}

export function rememberHands(table: Element, view: View, positions: Map<string, DOMRect>) {
  // A scrolling mat can recenter the lower hand as rows enter and leave.
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  const near = dockedHandBounds(table.querySelector('.hand')) ?? mat
  for (const card of table.querySelectorAll<HTMLElement>('.hand [data-uid]'))
    rememberHandCard(card, near, positions)

  // Only a projected, visible face gets an individual origin. Preserve a
  // single anonymous origin even when the final sleeve leaves the board.
  const side = rival(view.side)
  positions.delete(fanKey(side))
  for (const face of view[side].hand) if (face.id) positions.delete(face.uid)
  const fan = opponentAnchor(table, side)
  if (!fan) return
  const origin = settledBox(fan.el, fan.box)
  positions.set(fanKey(side), origin)
  const top = table.hasAttribute('data-hand-grid') ? 0 : mat.top
  if (fan.el.matches('.opponentFan')) {
    // The final +N tile participates in the glide but has no back to lift.
    const backs = [...fan.el.querySelectorAll<HTMLElement>(':scope > .fanBack')].map(back =>
      rememberSlot(back, settledBox(back, back.getBoundingClientRect()),
        Math.max(top, origin.top), Math.min(mat.bottom, origin.bottom)))
    sleeves.set(origin, backs)
    return
  }
  for (const button of fan.el.querySelectorAll<HTMLElement>('[data-opponent-uid]')) {
    const box = visibleBox(button)
    if (!box) continue
    const slot = settledBox(button, box)
    rememberPose(positions, button.dataset.opponentUid!, rememberSlot(button, slot, top, mat.bottom))
  }
}

export function handOrigin(positions: Map<string, DOMRect>, side: Side, uid?: string) {
  const card = uid && positions.get(uid)
  if (card) return card
  const fan = positions.get(fanKey(side))
  if (fan) return smallCard(fan)
}

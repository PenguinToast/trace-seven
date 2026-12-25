import type { Face } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight } from './cardFlight.ts'
import { sleeveTilt } from './drawFeedback.ts'
import { glide } from './glide.ts'
import { hqOrigins } from './hqOrder.ts'
import { returnHQ } from './hqReturn.ts'
import { animateTurn, hqTurn, turningSlot, type Turn } from './hqTurn.ts'
import { startTogether, trackLocalMotion } from './motionLifecycle.ts'

type Opening = { back: HTMLElement; elapsed: number }
export type Fan = { faces: Face[]; cards: HTMLElement[]; centers: number[]; focus?: string; opening: Map<HTMLElement, Opening> }

export function hqFan(root: HTMLElement, faces: Face[], focus?: string): Fan {
  const cards = [...root.querySelectorAll<HTMLElement>('.opponentFan > span, :scope > button:not(.opponentFan)')]
  const centers = cards.map(card => card.offsetLeft + card.offsetWidth / 2 +
    (card.parentElement === root ? 0 : card.parentElement!.offsetLeft))
  return { faces, cards, centers, focus, opening: new Map() }
}

const borrowed = new WeakMap<HTMLElement, ReturnType<typeof sleeveTilt>>()

// The slot survives a pan and a refit but the original sleeve does not.
// Use its bottom pivot, including the tilt before another card left HQ.
export function hqBackPose(card: HTMLElement) {
  const fan = card.parentElement!
  const { angle, rise } = borrowed.get(card) ?? sleeveTilt(Number(card.style.getPropertyValue('--hq-index')), fan.children.length)
  const radians = angle * Math.PI / 180
  const edge = parseFloat(fan.style.getPropertyValue('--opponent-space')) + parseFloat(fan.style.getPropertyValue('--opponent-extra'))
  const height = card.offsetHeight, box = card.getBoundingClientRect()
  return {
    x: box.left + box.width / 2 + height * .5 * Math.sin(radians),
    y: fan.getBoundingClientRect().top + edge - 2 + height * (rise / 100 - .5 * Math.cos(radians)),
    width: card.offsetWidth, angle,
  }
}

const mixing = new WeakMap<Element, Animation[]>()

// Returns start after the new hand has fitted. Respect their actual
// stagger and any score flight without delaying an empty return.
export function deferHQMix(root: Element, ms: number) {
  for (const move of mixing.get(root) ?? []) {
    const effect = move.effect!
    effect.updateTiming({ delay: Math.max(Number(effect.getTiming().delay), Number(move.currentTime) + duration(ms)) })
  }
}

// Once the whole breach is over, gather just the anonymous backs in
// two overlapping packets, cross them and fan them out again. Keep the
// overflow count stationary. The Corp's own cards never change order.
function mixBacks(next: Fan, wait: number) {
  const backs = next.cards.filter(el => el.matches('.fanBack'))
  if (backs.length < 2) return []
  const center = (next.centers[0] + next.centers[backs.length - 1]) / 2
  const reach = Math.min(backs[0].offsetWidth * .36, (next.centers[1] - next.centers[0]) * .48)
  return backs.map((back, i) => {
    const direction = i % 2 ? 1 : -1
    const gather = (center - next.centers[i]) * .78
    const move = back.animate([
      { translate: '0px 0px', easing: 'ease-in-out' },
      { translate: (gather + direction * reach) + 'px -4px', offset: .37, easing: 'ease-in-out' },
      { translate: (gather - direction * reach) + 'px ' + (direction * 5 - 6) + 'px', offset: .64, easing: 'ease-in-out' },
      { translate: '0px 0px' },
    ], { delay: duration(wait + hqTurn), duration: duration(305) })
    return move
  })
}

// Exchange the two full-size surfaces edge-on inside the same strip.
export function flipHQ(root: HTMLElement, before: Fan, next: Fan, pull?: string) {
  if (document.documentElement.classList.contains('still') || root.closest('[data-seek]')) return
  if (!before.faces.some(f => f.id) && !next.faces.some(f => f.id)) return
  const origins = hqOrigins(before.faces, next.faces, before.focus)
  const { layer, fx, moves } = cardFlight('hqFlip')
  const turns: Turn[] = []
  for (const [i, card] of next.cards.entries()) {
    const from = origins[i]
    const old = before.cards[from]
    if (!old) continue
    const shift = before.faces.length === next.faces.length ? 0 : before.centers[from] - next.centers[i]
    if (shift) glide(card, undefined, shift)
    const turningUp = !!card.dataset.opponentUid
    const opening = before.opening.get(old)
    if (!opening && turningUp === !!old.dataset.opponentUid) continue
    if (turningUp && card.dataset.opponentUid === pull) {
      borrowed.set(card, sleeveTilt(from, before.cards.length))
      continue
    }
    if (!turningUp && old.hasAttribute('data-access-slot')) continue
    const sleeve = turningUp ? opening?.back ?? old : card
    const back = sleeve.matches('.fanBack') ? sleeve : sleeve.querySelector<HTMLElement>('.fanBack')
    const button = turningUp ? card : old
    const face = button.querySelector<HTMLElement>('.hqFace')
    if (!back || !face) continue

    // Never clone a button, preview or temporary handle into the layer.
    const pair = turningSlot(face, back, button, i, next.cards.length)
    layer.append(pair.slot)
    if (shift) glide(pair.slot, undefined, shift)
    const resume = opening && (turningUp ? opening.elapsed : hqTurn - opening.elapsed)
    turns.push({ ...pair, face, back, button, turningUp, resume })
  }
  if (turns.length) root.append(layer)
  let wait = 0
  for (const { button, slot, turningUp } of turns)
    if (!turningUp) wait = Math.max(wait, returnHQ(button, slot))
  const openings = turns.flatMap(card => animateTurn(fx, card, wait) ?? [])
  const mix = next.faces.some(f => f.id) ? [] : mixBacks(next, wait)
  // Both surfaces travel with the fan. Panning to the server on a short
  // screen must not cancel the turn before its first painted frame.
  startTogether([...moves, ...mix])
  const clear = trackLocalMotion(moves, () => {
    for (const opening of openings) opening.clear()
    layer.remove()
  })
  if (mix.length) mixing.set(root, mix)
  const stopMix = trackLocalMotion(mix, () => mixing.delete(root))
  return () => {
    for (const opening of openings) {
      const frame = opening.snapshot()
      if (frame) next.opening.set(opening.button, frame)
    }
    clear()
    stopMix()
  }
}

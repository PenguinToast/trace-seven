import type { CardFlight } from './cardFlight.ts'
import { paintedPose } from './cardPose.ts'
import type { HandSlot } from './handOrigins.ts'

const edge = 108
export const hqTurn = 2 * edge

// Both printings ride one card. The back rests higher and pivots around
// the bottom of its sleeve. Bring that pose to the face's centered tilt
// continuously, including the instant the artwork changes edge-on.
export function turningSlot(face: HTMLElement, back: HTMLElement, button: HTMLElement, index: number, count: number) {
  const slot = document.createElement('span')
  slot.className = 'hqFlipSlot'
  slot.style.cssText = button.style.cssText
  slot.style.left = `calc(50% + ${index - (count - 1) / 2} * var(--step) - var(--sleeve-width) / 2)`
  const front = face.cloneNode(true) as HTMLElement
  front.className = 'hqFlipFace'
  const reverse = back.cloneNode(true) as HTMLElement
  reverse.className = 'hqFlipBack'
  reverse.removeAttribute('style')
  slot.append(reverse, front)

  const down = { transformOrigin: 'center bottom',
    transform: `translateY(calc(var(--edge-height) - 100% - 2px)) ${back.style.transform}` }
  const up = { transformOrigin: 'center',
    transform: 'translateY(calc((var(--fan-height) - 100%) / 2)) translateY(var(--rise)) rotate(var(--angle))' }
  // Start at the face position so a pulse can return before concealment.
  slot.style.transform = up.transform
  return { slot, front, reverse, down, up, below: index + 1, above: count + index + 1 }
}

export type Turn = ReturnType<typeof turningSlot> & {
  button: HTMLElement; back: HTMLElement; face: HTMLElement; turningUp: boolean; resume?: number
}

type Moving = { card: Turn; move: Animation }
const opening = new WeakMap<Element, Moving>()
const interrupted = new WeakMap<Element, HandSlot>()

// Closing the decision can shift the whole mat. Sample before React
// updates it, even if an identical copy will reuse the same button.
export function captureHQTurn(row: Element, uid: string) {
  const image = row.closest('.table')?.querySelector('[data-opponent-uid="' + CSS.escape(uid) + '"] .hqFace img')
  const active = image && opening.get(image)
  if (!active) return
  const { card: { slot, reverse, front }, move } = active
  if (!slot.isConnected || move.playState === 'idle' || move.playState === 'finished') return
  const back = (move.effect!.getComputedTiming().progress ?? 0) < .5
  const printing = back ? reverse : front
  const surface = printing.querySelector<HTMLElement>(back ? '.cardback' : 'img')!
  const turn = parseFloat(getComputedStyle(printing).rotate.split(' ').at(-1)!) || 0
  const top = Math.max(0, slot.closest('.opponentHand')!.getBoundingClientRect().top)
  interrupted.set(image, { ...paintedPose(slot), surface, back, turn, clip: `inset(${top}px 0 0)` })
  queueMicrotask(() => interrupted.delete(image))
}

export function interruptedTurn(image: Element) {
  return interrupted.get(image)
}

export function animateTurn(fx: CardFlight['fx'], card: Turn, wait: number) {
  const { slot, front, reverse, up, down, below, above, turningUp, resume, face, back } = card
  const start = resume === undefined ? wait : -resume
  const turn = fx(slot, turningUp ? [down, up] : [up, down], hqTurn, start, 'ease-in-out')
  // Switch which neighbors overlap the card only when it is edge-on.
  fx(slot, [{ zIndex: turningUp ? below : above, easing: 'steps(1)' },
    { zIndex: turningUp ? above : below, offset: .5 }, { zIndex: turningUp ? above : below }], hqTurn, start)
  const sign = turningUp ? 1 : -1
  fx(turningUp ? reverse : front, [
    { rotate: 'y 0deg', easing: 'ease-in' }, { rotate: 'y ' + 90 * sign + 'deg' },
  ], edge, start)
  fx(turningUp ? front : reverse, [
    { rotate: 'y ' + -90 * sign + 'deg', easing: 'ease-out' }, { rotate: 'y 0deg' },
  ], edge, start + edge)
  // Keep the actual controls live during the exchange.
  fx(turningUp ? face : back, [{ opacity: 0 }, { opacity: 0 }], hqTurn, start)
  if (!turningUp) return
  const image = face.querySelector('img')!
  opening.set(image, { card, move: turn })
  return {
    button: card.button,
    snapshot() {
      if (turn.playState === 'idle' || turn.playState === 'finished') return
      const elapsed = Number(turn.currentTime) * hqTurn / Number(turn.effect!.getTiming().duration) - start
      return { back, elapsed: Math.max(0, Math.min(hqTurn, elapsed)) }
    },
    clear() { opening.delete(image) },
  }
}

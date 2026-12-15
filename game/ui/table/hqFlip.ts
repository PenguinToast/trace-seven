import type { Face } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cardFlight } from './cardFlight.ts'
import { glide } from './glide.ts'
import { hqOrigins } from './hqOrder.ts'
import { onMotionEnd } from './motionLifecycle.ts'

export type Fan = { faces: Face[]; cards: HTMLElement[]; centers: number[]; focus?: string }

const edge = 106
export const hqTurn = edge + 110

export function hqFan(root: HTMLElement, faces: Face[], focus?: string): Fan {
  const cards = [...root.querySelectorAll<HTMLElement>('.opponentFan > span, :scope > button:not(.opponentFan)')]
  const centers = cards.map(card => card.offsetLeft + card.offsetWidth / 2 +
    (card.parentElement === root ? 0 : card.parentElement!.offsetLeft))
  return { faces, cards, centers, focus }
}

// Once the whole breach is over, gather just the anonymous backs in
// two overlapping packets, cross them and fan them out again. Keep the
// overflow count stationary. The Corp's own cards never change order.
function mixBacks(next: Fan) {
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
    ], { delay: duration(hqTurn), duration: duration(305) })
    move.id = 'boardMotion'
    return move
  })
}

// Exchange the two full-size surfaces edge-on inside the same strip.
export function flipHQ(root: HTMLElement, before: Fan, next: Fan) {
  if (document.documentElement.classList.contains('still') || root.closest('[data-seek]')) return
  if (!before.faces.some(f => f.id) && !next.faces.some(f => f.id)) return
  const origins = hqOrigins(before.faces, next.faces, before.focus)
  const { layer, fx, moves } = cardFlight('hqFlip')
  for (const [i, card] of next.cards.entries()) {
    const from = origins[i]
    const old = before.cards[from]
    if (!old) continue
    const shift = before.faces.length === next.faces.length ? 0 : before.centers[from] - next.centers[i]
    if (shift) glide(card, undefined, shift)
    const turningUp = !!card.dataset.opponentUid
    if (turningUp === !!old.dataset.opponentUid) continue
    const sleeve = turningUp ? old : card
    const back = sleeve.matches('.fanBack') ? sleeve : sleeve.querySelector<HTMLElement>('.fanBack')
    const button = turningUp ? card : old
    const face = button.querySelector<HTMLElement>('.hqFace')
    if (!back || !face) continue

    // The outgoing surface is paint only. Never copy a button, preview
    // or card handle into the hidden hand.
    const outgoing = (turningUp ? back : face).cloneNode(true) as HTMLElement
    if (turningUp) {
      // Keep the original overlap with the sleeves on both sides.
      outgoing.style.zIndex = String(i + 1)
    } else {
      outgoing.className = 'hqFlipFace'
      outgoing.style.cssText = old.style.cssText
    }
    outgoing.style.left = `calc(${next.centers[i]}px - var(--sleeve-width) / 2)`
    layer.append(outgoing)
    if (shift) glide(outgoing, undefined, shift)
    const sign = turningUp ? 1 : -1
    fx(outgoing, [
      { rotate: 'y 0deg', easing: 'ease-in' }, { rotate: 'y ' + 90 * sign + 'deg' },
    ], edge)
    fx(turningUp ? face : back, [
      { rotate: 'y ' + -90 * sign + 'deg', easing: 'ease-out' }, { rotate: 'y 0deg' },
    ], hqTurn - edge, edge)
  }
  const mix = next.faces.some(f => f.id) ? [] : mixBacks(next)
  const stopMix = () => mix.forEach(move => move.cancel())
  if (!moves.length) return stopMix
  root.append(layer)
  // Both surfaces travel with the fan. Panning to the server on a short
  // screen must not cancel the turn before its first painted frame.
  for (const move of moves) move.id = 'boardMotion'
  const clear = () => {
    layer.remove()
    for (const move of moves) move.cancel()
  }
  onMotionEnd(moves.at(-1)!, clear)
  return () => {
    clear()
    stopMix()
  }
}

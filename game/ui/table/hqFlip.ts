import type { Face } from '../../types.ts'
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

// An edge sleeve is larger than the upright face. Exchange the two
// surfaces edge-on, without ever resizing the row or the hit targets.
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
    const width = turningUp ? 'var(--sleeve-width)' : 'var(--card-width)'
    outgoing.style.left = `calc(${next.centers[i]}px - ${width} / 2)`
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
  if (!moves.length) return
  root.append(layer)
  // Both surfaces travel with the fan. Panning to the server on a short
  // screen must not cancel the turn before its first painted frame.
  for (const move of moves) move.id = 'boardMotion'
  const clear = () => {
    layer.remove()
    for (const move of moves) move.cancel()
  }
  onMotionEnd(moves.at(-1)!, clear)
  return clear
}

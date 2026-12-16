import { duration } from '../animationSpeed.ts'
import { settledCenter } from './glide.ts'
import { visibleBox } from './motionElements.ts'

// Shared lift and times in milliseconds from takeoff for a played card or a single trash reveal.
// Both animation paths apply the player's speed and replay rate once.
export const cardReveal = { turn: 68, edge: 165, peak: 237, face: 286, settle: 332, release: 830, peakScale: 1.035 } as const

// Build the overlay off the board. Attach after measuring the real slots,
// before laying out any captions that need to avoid other flights.
export function cardFlight(name: string, options: { wait?: number; fill?: FillMode; easing?: string } = {}) {
  const { wait = 0, fill = 'both', easing } = options
  const layer = document.createElement('div')
  layer.className = name
  layer.setAttribute('aria-hidden', 'true')
  const moves: Animation[] = []
  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0, curve = easing) {
    const move = el.animate(frames, { duration: duration(ms), delay: duration(wait + delay), fill, easing: curve })
    moves.push(move)
    return move
  }
  return { layer, moves, fx }
}

export type CardFlight = ReturnType<typeof cardFlight>

export const pose = (x: number, y: number, angle: number, scale: number, opacity = 1) => ({
  transform: `translate(${x}px, ${y}px) rotate(${angle}deg) scale(${scale})`, opacity,
})

// Capture the entire landing before starting any animation. The rotated
// bounding box gives the center, but the printed card needs its flat width.
export function handSlot(table: Element, uid: string) {
  const id = CSS.escape(uid)
  return table.querySelector<HTMLElement>('.hand [data-uid="' + id + '"], .opponentHand [data-opponent-uid="' + id + '"]')
}

export function handLanding(el: HTMLElement) {
  const box = visibleBox(el)
  if (!box) return
  const wrap = el.closest<HTMLElement>('.cardWrap') ?? el
  const angle = parseFloat(wrap.style.getPropertyValue('--angle')) || 0
  return { ...settledCenter(el, box), slot: { el, angle, width: el.offsetWidth } }
}

export type Landing = { x: number; y: number; slot?: { el: HTMLElement; angle: number; width: number } }

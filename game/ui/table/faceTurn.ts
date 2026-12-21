import { duration } from '../animationSpeed.ts'
import { trackFlight } from './motionLifecycle.ts'

export function showStrength(el: Element, moves: Animation[]) {
  const strength = el.querySelector('.tokens [data-stat="strength"]')
  if (strength) moves.push(strength.animate([
    { opacity: 0, scale: 0.9 }, { opacity: 1, scale: 1 },
  ], { delay: duration(116), duration: duration(100), easing: 'ease-out', fill: 'backwards' }))
}

// Keep the button, counters and all pointer geometry stationary. Show
// only one surface per half-turn so no mirrored side can bleed through.
const turning = new WeakMap<Element, () => void>()
export function turnFace(front: Element, back: Element, axis: 'X' | 'Y', moves?: Animation[]) {
  const slot = front.parentElement!
  turning.get(slot)?.()
  back.classList.add('faceReverse')
  back.setAttribute('aria-hidden', 'true')
  front.after(back)
  const turn = (angle: number) => 'perspective(600px) rotate' + axis + '(' + angle + 'deg)'
  const edge = duration(85)
  const away = back.animate([
    { opacity: 1, transform: turn(0) },
    { opacity: 1, transform: turn(-90) },
  ], { duration: edge, easing: 'ease-in' })
  const reveal = front.animate([
    { transform: turn(90) },
    { transform: turn(-5), offset: 0.73 },
    { transform: turn(0) },
  ], { delay: edge, duration: duration(155), easing: 'ease-out', fill: 'backwards' })
  const phases = [away, reveal]
  if (slot.matches('.face')) showStrength(slot, phases)
  moves?.push(...phases)
  // A rez can finish underneath an immediate break. A new face, seek or
  // reduced motion always retires both halves together.
  const stop = trackFlight(phases, () => {
    back.remove()
    turning.delete(slot)
  }, undefined, { end: reveal, input: moves ? 'keep' : undefined })
  turning.set(slot, stop)
  return stop
}

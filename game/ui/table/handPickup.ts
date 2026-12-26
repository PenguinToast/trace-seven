import type { CardFlight } from './cardFlight.ts'
import { boardPanning } from './focus.ts'
import { afterBoardScroll, type FlightStop } from './motionLifecycle.ts'
import { midX, midY } from './motionElements.ts'
import type { HandSlot } from './handOrigins.ts'
import './handPickup.css'

export function handClip({ clip }: HandSlot) {
  return typeof clip === 'string' ? clip : `inset(${clip.top}px 0 ${clip.bottom}px)`
}

export function part(layer: Element, name: string, x: number, y: number) {
  const el = document.createElement('div')
  el.className = name
  el.style.left = x + 'px'
  el.style.top = y + 'px'
  layer.append(el)
  return el
}

// Reuse the departing artwork. A keyed sleeve can still be in React's
// live fan, so copy just its public back in that case, never its button.
export function departingArt(slot: HandSlot) {
  // A held surface is already ours to move into the flight.
  const live = slot.surface.isConnected && !slot.surface.closest('.handPickup')
  const art = live ? slot.surface.cloneNode(true) as HTMLElement : slot.surface
  if (slot.back) art.classList.add('departingBack')
  else if (art.matches('img')) art.classList.add('cardart')
  return art
}

// Keep the outgoing surfaces painted while a prompt pans the board.
// The cut takes over these same positions in the frame the hold ends.
export function holdHand(slots: HandSlot[]) {
  if (!slots.length) return
  const layer = document.createElement('div')
  layer.className = 'handPickup'
  layer.setAttribute('aria-hidden', 'true')
  for (const slot of slots) {
    const mask = part(layer, 'trashLift', 0, 0)
    mask.style.clipPath = handClip(slot)
    const card = part(mask, 'pickupCard', midX(slot.box), midY(slot.box))
    card.style.width = slot.width + 'px'
    card.style.height = slot.strip + 'px'
    card.style.rotate = slot.angle + 'deg'
    if (slot.turn) card.style.transform = `rotateY(${slot.turn}deg)`
    card.append(departingArt(slot))
  }
  return layer
}

// Replace departing cards in the same paint on a settled desktop grid.
// A stacked mat can still resize and scroll as the next prompt fits.
export function launchHandFlight(arena: HTMLElement, slots: HandSlot[], start: () => FlightStop | undefined,
  options: { receipt: boolean }) {
  if (slots.length && !boardPanning() && getComputedStyle(arena).display === 'grid') return start()
  return afterBoardScroll(arena, start, { ...options, hold: holdHand(slots) })
}

// Preserve the old scrollport's crop until the card lifts clear.
export function liftHand(batch: CardFlight, slot: HandSlot, delay: number, ms = 120) {
  const mask = part(batch.layer, 'trashLift', 0, 0)
  batch.fx(mask, [{ clipPath: handClip(slot) }, { clipPath: 'inset(0px)' }], ms, delay)
  return mask
}

// Animating clip-path repaints the mask through a flip or staggered cut.
// Slide viewport-sized clips apart instead. Their absolute offsets are
// top, -bottom and 0, so the card follows its original path throughout.
export function liftCarry(batch: CardFlight, slot: HandSlot, delay = 0, ms = 120) {
  if (typeof slot.clip === 'string') return liftHand(batch, slot, delay, ms)
  const { top, bottom } = slot.clip
  return liftEdges(batch, 'Y', [top, -top - bottom, bottom], delay, ms)
}

export function liftEdges(batch: CardFlight, axis: 'X' | 'Y', offsets: number[], delay: number, ms = 120) {
  let parent = batch.layer
  for (const offset of offsets) {
    if (!offset) continue
    const edge = part(parent, 'trashLift', 0, 0)
    edge.style.overflow = 'clip'
    batch.fx(edge, [{ transform: `translate${axis}(${offset}px)` }, { transform: 'none' }], ms, delay)
    parent = edge
  }
  return parent
}

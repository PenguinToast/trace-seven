import { interruptedTurn } from './hqTurn.ts'
import { previousHandSlot, rememberPose } from './handOrigins.ts'
import { paintedPose } from './cardPose.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { midX, midY } from './motionElements.ts'
import { startTogether, trackFlight } from './motionLifecycle.ts'

// Runner handles can change on every access, even for identical titles.
// Follow the painted slot, including an unfinished return when HQ closes.
const raised = new WeakMap<Element, { face: HTMLElement; clear: () => void }>()

// A confirmed steal or trash owns the slot, even if the next copy
// reuses its button. Retire the pulse before queuing any return.
export function departingAccess(positions: Map<string, DOMRect>, uid: string) {
  const slot = previousHandSlot(positions, uid)
  const active = slot && raised.get(slot.surface)
  const flip = slot && interruptedTurn(slot.surface)
  if (flip) {
    active?.clear()
    return rememberPose(positions, uid, flip)
  }
  if (!active) return
  const pose = paintedPose(active.face)
  const image = active.face.querySelector('img')!
  active.clear()
  return rememberPose(positions, uid, { ...pose, clip: 'inset(0px)', back: false, surface: image })
}

export function trackHQ(card: HTMLElement, face: HTMLElement, batch: CardFlight, anchors: Element[]) {
  const image = card.querySelector('img')!
  raised.get(image)?.clear()
  const clear = trackFlight(batch.moves, () => {
    batch.layer.remove()
    raised.delete(image)
  }, anchors, { input: 'keep' })
  raised.set(image, { face, clear })
  return clear
}

// Ease the same foreground image and the opaque art underneath it home.
// At breach end the closing flip supplies its own paint-only surface.
export function returnHQ(card: HTMLElement, target: HTMLElement) {
  const active = raised.get(card.querySelector('img')!)
  if (!active) return 0
  const { face, clear } = active
  const { opacity, angle, width, box: start } = paintedPose(face)
  const { boxShadow } = getComputedStyle(face)
  const badge = face.querySelector('.openHandValue')
  const points = badge && getComputedStyle(badge)
  const badgeStart = points && { left: points.left, bottom: points.bottom }
  clear()
  if (!opacity || !target.isConnected || target.closest('.still, [data-seek]')) return 0
  const end = target.getBoundingClientRect()
  const dx = midX(start) - midX(end), dy = midY(start) - midY(end)
  // Closing the panel can give a replay's faceup fan more room. Both
  // surfaces must scale from the old printing to the newly fitted slot.
  const fitted = getComputedStyle(target)
  const size = width / parseFloat(fitted.width)
  const ms = Math.min(180, 95 + Math.hypot(dx, dy) * 15)
  const batch = cardFlight('hqReturn', { easing: 'ease-in-out' })
  face.className = 'hqReturnCard'
  delete face.dataset.accessUid
  face.style.width = fitted.width
  face.style.height = fitted.height
  face.style.left = midX(end) - parseFloat(face.style.width) / 2 + 'px'
  face.style.top = midY(end) - parseFloat(face.style.height) / 2 + 'px'
  batch.layer.append(face)
  document.body.append(batch.layer)
  const rest = { translate: '0px 0px', scale: 1 }
  batch.fx(face, [{ translate: dx + 'px ' + dy + 'px', scale: size, opacity, boxShadow },
    { ...rest, opacity: 0, boxShadow: 'none' }], ms)
  // The private face is inside a tilted button. A replay button and
  // the closing flip already translate in screen coordinates.
  const a = target.matches('.hqFace') ? -angle * Math.PI / 180 : 0
  const x = dx * Math.cos(a) - dy * Math.sin(a), y = dx * Math.sin(a) + dy * Math.cos(a)
  const rise = parseFloat(target.style.getPropertyValue('--rise')) || 0
  const offset = (size - 1) * rise * parseFloat(face.style.height) / 100
  batch.fx(target, [{ translate: x + 'px ' + (y - offset) + 'px', scale: size }, rest], ms)
  const value = target.querySelector('.openHandValue')
  if (badgeStart && badge && value) {
    const { left, bottom } = getComputedStyle(value)
    for (const el of [badge, value]) batch.fx(el, [badgeStart, { left, bottom }], ms)
  }
  // Start the composited face and the underlying art on the same frame.
  startTogether(batch.moves)
  trackHQ(card, face, batch, [target])
  return ms
}

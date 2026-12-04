import { midX, midY } from './table/motionElements.ts'
import './heistMotion.css'

export type HeistSlot = 'runner' | 'signature' | 'lead' | 'support' | 'loot' | 'collection'

function visible(el: Element | null) {
  if (!el) return
  const box = el.getBoundingClientRect()
  if (box.width && box.height && el.contains(document.elementFromPoint(midX(box), midY(box)))) return box
}

function flyCard(effect: HTMLElement, card: HTMLImageElement, start: DOMRect, slot: DOMRect, thumbnail: DOMRect) {
  const dx = midX(start) - midX(thumbnail)
  const dy = midY(start) - midY(thumbnail)
  const distance = Math.hypot(dx, dy)
  // A short hop or a flight across a hinge reads better as a pulse.
  if (distance <= 48 || matchMedia('(horizontal-viewport-segments: 2), (vertical-viewport-segments: 2)').matches) return 0

  const ms = Math.min(350, 175 + distance * .26)
  card.style.left = midX(thumbnail) - slot.left + 'px'
  card.style.top = midY(thumbnail) - slot.top + 'px'
  effect.append(card)
  const arc = Math.min(52, distance * .12)
  const pose = (x: number, y: number, tilt: number, scale: number) =>
    'translate(-50%, -50%) translate(' + x + 'px,' + y + 'px) rotate(' + tilt + 'deg) scale(' + scale + ')'
  card.animate([
    { transform: pose(dx, dy, 0, .88), opacity: .8 },
    { transform: pose(dx * .55, dy * .55 - arc, Math.sign(dx) * 8, 1.05), opacity: 1, offset: .43 },
    { transform: pose(0, 0, 0, .42), opacity: 0 },
  ], { duration: ms, easing: 'cubic-bezier(.24,.65,.28,1)' })
  return ms
}

// The choice commits immediately. Sample the artwork while the picker is
// still open, then find the receiving slot after React has closed it.
export function handoff(from: Element | null, art: string, slot: HeistSlot) {
  if (document.documentElement.classList.contains('still')) return
  const start = visible(from)
  // Retain the face before its picker unmounts. If the art is still
  // loading at the next frame, just light the slot without a late flight.
  const card = start && new Image()
  if (card) card.src = art
  requestAnimationFrame(() => {
    const target = document.querySelector('[data-heist-slot="' + slot + '"]')
    const end = visible(target)
    if (!target || !end || document.documentElement.classList.contains('still')) return
    const effect = document.createElement('div')
    effect.className = 'heistReceipt'
    effect.setAttribute('aria-hidden', 'true')
    Object.assign(effect.style, { left: end.left + 'px', top: end.top + 'px', width: end.width + 'px', height: end.height + 'px' })
    const light = document.createElement('div')
    effect.append(light)
    document.body.append(effect)
    const ms = start && card?.naturalWidth
      ? flyCard(effect, card, start, end, visible(target.querySelector('.loadoutArt')) ?? end)
      : 0
    const glow = light.animate([{ opacity: 0 }, { opacity: 1, offset: .2 }, { opacity: 0 }],
      { duration: 360, delay: ms * .68, fill: 'both' })
    // Never chase a moving destination or cover the next choice.
    const events = new AbortController()
    function clear() {
      events.abort()
      effect.remove()
    }
    for (const event of ['pointerdown', 'keydown', 'scroll', 'resize', 'blur'])
      window.addEventListener(event, clear, { capture: true, signal: events.signal })
    glow.onfinish = glow.oncancel = clear
  })
}

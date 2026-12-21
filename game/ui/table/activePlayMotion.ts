import { msg } from '../../engine/messages.ts'
import { duration } from '../animationSpeed.ts'
import { boardFlash, midX, midY, visibleBox } from './motionElements.ts'
import { motionText } from './motionText.ts'

// Keep the last public position for the ordinary discard flight.
export function rememberActivePlays(table: Element, positions: Map<string, DOMRect>) {
  for (const dock of table.querySelectorAll<HTMLElement>('[data-play-source]')) {
    const box = visibleBox(dock.querySelector('.activePlayArt'))
    if (box) positions.set(dock.dataset.playSource!, box)
  }
}

// This runs before the normal flip starts, so the card's resting rectangle
// is still measurable. Only the exit changes. Cancelling any part of the
// flight uncovers the real, already interactive dock and warning.
export function dockActivePlay(tile: HTMLElement, card: HTMLElement, title: HTMLElement, moves: Animation[], hold: number) {
  const table = tile.parentElement!
  const uid = tile.dataset.playUid
  if (!uid) return false
  const dock = table.querySelector<HTMLElement>('[data-play-source="' + CSS.escape(uid) + '"]')
  if (!dock) return false
  const current = !!dock.dataset.current
  if (tile.hasAttribute('data-compact')) {
    if (current) moves.push(boardFlash(dock, { color: 'var(--dock-ink)', ms: 360, peak: .25 }))
    return false
  }
  const art = dock.querySelector('.activePlayArt')!
  const end = visibleBox(art)
  if (!end) return false
  const start = card.getBoundingClientRect()
  const scale = end.width / start.width
  const cropped = Math.max(0, start.height * scale - end.height)
  const focal = parseFloat(getComputedStyle(art).objectPosition.split(' ')[1]) / 100
  const dx = midX(end) - midX(start), dy = midY(end) - midY(start) + cropped * (.5 - focal)
  const travel = 320, arrival = hold + travel
  function move(el: Element, frames: Keyframe[], delay: number, ms: number, fill: FillMode = 'both') {
    moves.push(el.animate(frames, { delay: duration(delay), duration: duration(ms), easing: 'ease-in-out', fill }))
  }
  if (current) tile.dataset.currentReveal = dock.dataset.current
  else tile.dataset.lockdown = ''
  const brackets = document.createElement('span')
  brackets.className = 'lockdownBrackets'
  brackets.setAttribute('aria-hidden', 'true')
  const badge = document.createElement('span')
  badge.className = 'lockdownStamp'
  if (!current) badge.append(dock.querySelector('.glyph')!.cloneNode(true))
  badge.append(motionText(current ? msg('current') : msg('lockdown')))
  // Borrow the hidden dock's space above the mat, clear of the printed title.
  if (current || start.top - end.top < 48) badge.dataset.small = ''
  brackets.append(badge)
  card.append(brackets)
  move(brackets, [{ opacity: 0, transform: 'scale(1.12)' }, { opacity: 1, transform: 'none' }], 240, 145)
  move(brackets, [{ opacity: 1 }, { opacity: 0 }], hold - 45, 95, 'forwards')
  move(title, [{ opacity: 1 }, { opacity: 0 }], hold, 110, 'forwards')
  move(card, [
    { transform: 'none' },
    { transform: `translate(${dx * .5 + 18}px,${dy * .5 - 18}px) rotate(-7deg) scale(${(1 + scale) / 2})` },
    { transform: `translate(${dx}px,${dy}px) scale(${scale})` },
  ], hold, travel, 'forwards')
  move(card, [{ clipPath: 'inset(-35px)' }, {
    clipPath: `inset(${cropped * focal / scale}px 0 ${cropped * (1 - focal) / scale}px 0)`,
  }], arrival - 105, 105, 'forwards')
  move(card, [{ opacity: 1 }, { opacity: 0 }], arrival, 38, 'forwards')
  // Grow the empty band on the compositor. Changing its clip on every
  // frame repaints the whole dock. Reveal the contents at their full width.
  move(dock, [
    { opacity: 0, transformOrigin: 'left center', transform: 'scaleX(0)' },
    { opacity: 1, transformOrigin: 'left center', transform: 'scaleX(1)' },
  ], arrival - 240, 190, 'backwards')
  move(art, [{ opacity: 0 }, { opacity: 1 }], arrival - 16, 16, 'backwards')
  for (const label of dock.querySelectorAll(':scope > span, :scope > .glyph')) {
    move(label, [{ opacity: 0 }, { opacity: 1 }], arrival - 50, 95, 'backwards')
  }
  if (current) return true
  for (const pin of table.querySelectorAll('.lockdownPin')) {
    move(pin, [{ opacity: 0, transform: 'translateY(-18px)' }, { opacity: 1, transform: 'none' }], arrival, 135, 'backwards')
  }
  const warning = table.querySelector('.lockdownWarning')
  if (warning) move(warning, [{ opacity: 0, transform: 'scaleX(.92)' }, { opacity: 1, transform: 'none' }], arrival + 55, 135, 'backwards')
  return true
}

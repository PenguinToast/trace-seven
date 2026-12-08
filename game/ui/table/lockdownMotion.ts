import { msg } from '../../engine/messages.ts'
import { duration } from '../animationSpeed.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { motionText } from './motionText.ts'

// Save the public face's last slot for the ordinary flight to Archives.
export function rememberLockdown(table: Element, positions: Map<string, DOMRect>) {
  const dock = table.querySelector<HTMLElement>('[data-lockdown-source]')
  const box = visibleBox(dock?.querySelector('.lockdownArt'))
  if (dock && box) positions.set(dock.dataset.lockdownSource!, box)
}

// This runs before the normal flip starts, so the card's resting rectangle
// is still measurable. Only the exit changes. Cancelling any part of the
// flight uncovers the real, already interactive dock and warning.
export function dockLockdown(tile: HTMLElement, card: HTMLElement, title: HTMLElement, moves: Animation[], hold: number) {
  const table = tile.parentElement!
  const dock = table.querySelector<HTMLElement>('[data-lockdown-source]')
  if (!dock || dock.dataset.lockdownSource !== tile.dataset.playUid || tile.hasAttribute('data-compact')) return false
  const art = dock.querySelector('.lockdownArt')!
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
  tile.dataset.lockdown = ''
  const brackets = document.createElement('span')
  brackets.className = 'lockdownBrackets'
  const badge = document.createElement('span')
  badge.className = 'lockdownStamp'
  badge.append(dock.querySelector('.glyph')!.cloneNode(true), motionText(msg('Lockdown')))
  // The dock is still hidden during the hold. Borrow its space above
  // a short mat so the stamp never covers the printed title or cost.
  if (start.top - end.top < 48) badge.dataset.small = ''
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
  move(dock, [{ opacity: 0, clipPath: 'inset(0 100% 0 0)' }, { opacity: 1, clipPath: 'inset(0)' }],
    arrival - 240, 190, 'backwards')
  move(art, [{ opacity: 0 }, { opacity: 1 }], arrival - 16, 16, 'backwards')
  for (const label of dock.querySelectorAll('span')) {
    move(label, [{ opacity: 0 }, { opacity: 1 }], arrival - 53, 95, 'backwards')
  }
  for (const pin of table.querySelectorAll('.lockdownPin')) {
    move(pin, [{ opacity: 0, transform: 'translateY(-18px)' }, { opacity: 1, transform: 'none' }], arrival, 135, 'backwards')
  }
  const warning = table.querySelector('.lockdownWarning')
  if (warning) move(warning, [{ opacity: 0, transform: 'scaleX(.92)' }, { opacity: 1, transform: 'none' }], arrival + 55, 135, 'backwards')
  return true
}

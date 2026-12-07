import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import type { PaymentTally } from './changeSummary.ts'
import { boardFlash, midY } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import './paymentTally.css'

// Leave the original caption in the layout. A long payment must never
// push the ice, rig or next action out from under a player's pointer.
export function showPaymentTally(mat: Element, players: Element, tally: PaymentTally) {
  const arena = mat.querySelector('.arena')
  const ribbon = arena?.querySelector('.divider')
  const caption = ribbon?.querySelector(':scope > small')
  if (!arena || !ribbon || !caption || ribbon.querySelector('.outcomeCaption, :focus-visible')) return
  const layer = document.createElement('div')
  layer.className = 'paymentTally ' + tally.side
  layer.setAttribute('aria-hidden', 'true') // Both seat readouts already announce the receipt.
  const moves: Animation[] = []
  const labels: HTMLElement[] = []
  const ms = duration(840)
  // On short screens play can pan the entire ribbon out of the mat.
  // Borrow the Recent changes row without scrolling away from the action.
  const box = arena.getBoundingClientRect()
  const y = midY(ribbon.getBoundingClientRect())
  if (y < box.top + 21 || y > box.bottom - 21) {
    const rect = players.getBoundingClientRect()
    const row = players.querySelector('.pilot.' + tally.side + ' .seatChanges')!
    const top = Math.min(row.getBoundingClientRect().top, rect.bottom - 30)
    layer.classList.add('docked')
    layer.style.left = rect.left + 'px'
    layer.style.width = rect.width + 'px'
    layer.style.top = Math.max(rect.top, top) + 'px'
    mat.append(layer)
  } else {
    ribbon.append(layer)
    moves.push(caption.animate([
      { opacity: 1 }, { opacity: 0, offset: .12 }, { opacity: 0, offset: .88 }, { opacity: 1 },
    ], ms))
  }
  for (const [i, { message, amount }] of tally.shares.entries()) {
    const cell = document.createElement('span')
    const label = document.createElement('span')
    const title = document.createElement('bdi')
    const value = document.createElement('b')
    title.textContent = motionText(message)
    label.append(title)
    labels.push(label)
    value.textContent = amount + '₡'
    cell.append(label, value)
    layer.append(cell)
    const delay = 26 + i * 35
    moves.push(cell.animate([{ translate: '0 7px', opacity: 0 }, { translate: '0', opacity: 1 }],
      { duration: duration(127), delay: duration(delay), easing: 'ease-out', fill: 'backwards' }))
    moves.push(boardFlash(cell, { color: '#ffd36d', ms: 315, delay, peak: .32 }))
  }
  // Take a second line only if the full names won't fit in one.
  // The layout read is batched after all the cells are in the document.
  if (labels.length === 6 || (labels.length >= 4 && labels.some(el => el.scrollWidth > el.clientWidth)))
    layer.classList.add('dense')
  moves.push(layer.animate([
    { opacity: 0, scale: '.82 .25', easing: 'ease-out' },
    { opacity: 1, scale: '1', offset: .18 },
    { opacity: 1, scale: '1', offset: .8, easing: 'ease-in' },
    { opacity: 0, scale: '.88 .33' },
  ], ms))
  return clearFlight(layer, moves, ribbon, players)
}

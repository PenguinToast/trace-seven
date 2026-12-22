import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import { counterIcon } from '../cards/CardTokens.tsx'
import type { PaymentTally } from './changeSummary.ts'
import { boardFlash, midY } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import './paymentTally.css'

// A pinned fan can cover the divider, including on a scrolled mat.
// Fit the receipt beside it, then try a clear edge of the arena. In
// short landscape windows the fan's title is often the only free space.
function placeTally(layer: HTMLElement, mat: Element, arena: Element, ribbon: Element, shares: number) {
  const box = arena.getBoundingClientRect()
  const divider = ribbon.getBoundingClientRect()
  const height = 42
  const center = midY(divider) - height / 2
  let top = Math.max(box.top, Math.min(box.bottom - height, center))
  let left = box.left, right = box.right
  const fan = document.querySelector('.hostFan:not([data-yield])')
  const panel = fan?.getBoundingClientRect()
  if (panel && panel.bottom > top && panel.top < top + height && panel.left < right && panel.right > left) {
    const end = top === center && ribbon.querySelector('.choiceBadge')
      ? Math.min(right, divider.right - Math.min(divider.width * .32, 188)) : right
    const before = panel.left - left - 4, after = end - panel.right - 4
    const columns = Math.min(shares, 3)
    if (Math.max(before, after) >= columns * 56) {
      if (before >= after) right = Math.min(end, panel.left - 4)
      else { left = panel.right + 4; right = end }
    } else if (panel.top - box.top >= height + 4) top = box.top
    else if (box.bottom - panel.bottom >= height + 4) top = box.bottom - height
    else {
      layer.classList.add('fanTitle')
      fan!.append(layer)
      return
    }
  }
  if (top === center) {
    if (left !== box.left) layer.style.left = Math.max(0, left - divider.left) + 'px'
    if (right !== box.right) layer.style.right = Math.max(0, divider.right - right) + 'px'
    ribbon.append(layer)
  } else if (box.height >= height) {
    layer.classList.add('docked')
    layer.style.left = left + 'px'
    layer.style.width = right - left + 'px'
    layer.style.top = top + 'px'
    mat.append(layer)
  }
}

// Leave the original caption in the layout. A long payment must never
// push the ice, rig or next action out from under a player's pointer.
export function showPaymentTally(mat: Element, tally: PaymentTally) {
  const arena = mat.querySelector('.arena')
  const ribbon = arena?.querySelector('.divider')
  const caption = ribbon?.querySelector(':scope > small')
  if (!arena || !ribbon || !caption || ribbon.querySelector('.outcomeCaption, :focus-visible')) return
  const layer = document.createElement('div')
  layer.className = 'paymentTally ' + tally.side
  layer.setAttribute('aria-hidden', 'true')
  const moves: Animation[] = []
  const labels: HTMLElement[] = []
  const ms = duration(840)
  placeTally(layer, mat, arena, ribbon, tally.shares.length)
  if (!layer.parentElement) return
  if (layer.parentElement === ribbon) {
    moves.push(caption.animate([
      { opacity: 1 }, { opacity: 0, offset: .12 }, { opacity: 0, offset: .88 }, { opacity: 1 },
    ], ms))
  }
  for (const [i, { message, amount, recurringCredit, stealthCredit }] of tally.shares.entries()) {
    const cell = document.createElement('span')
    if (stealthCredit) cell.dataset.stealth = 'true'
    const label = document.createElement('span')
    const title = document.createElement('bdi')
    const value = document.createElement('b')
    title.textContent = motionText(message)
    label.append(title)
    labels.push(label)
    if (recurringCredit) value.append(String(amount), counterIcon('recurringCredit'))
    else value.textContent = amount + '₡'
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
  return clearFlight(layer, moves, ribbon)
}

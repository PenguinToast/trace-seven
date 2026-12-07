import { msg } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import type { RunCreditCue } from './changeSummary.ts'
import { creditTrack, type CreditFlight } from './creditTrail.ts'
import { boardFlash, midX, midY } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import './runCreditMotion.css'

type Anchor = { el: Element; box: DOMRect }

export function animateRunPass(slot: HTMLElement, change: RunCreditCue) {
  const ticket = slot.querySelector('.runPass')
  const moves: Animation[] = []
  const paint: Element[] = []
  if (change.kind !== 'close') {
    if (!ticket) return
    if (change.kind === 'open') {
      moves.push(ticket.animate([
        { opacity: 0, transform: 'translateX(-7px) scaleX(.04)' },
        { opacity: 1, transform: 'none' },
      ], { duration: duration(300), easing: 'cubic-bezier(.17,.82,.3,1)' }))
    } else {
      const gain = change.amount > 0
      moves.push(ticket.querySelector('b')!.animate([
        { translate: gain ? '0 -94%' : '0 94%' }, { translate: '0' },
      ], { duration: duration(292), easing: 'ease-out' }))
      const delta = document.createElement('i')
      delta.className = 'runDelta'
      delta.textContent = (gain ? '+' : '−') + Math.abs(change.amount) + '₡'
      slot.append(delta)
      paint.push(delta)
      moves.push(delta.animate([
        { opacity: 0, translate: '0 -6px' }, { opacity: 1, offset: .18 },
        { opacity: 1, offset: .60 }, { opacity: 0, translate: '0 -20px' },
      ], duration(415)))
    }
  } else {
    // A spent last credit and an unspent balance expiring are different
    // receipts. Neither takes anything from the permanent pool.
    const closing = document.createElement('span')
    closing.className = 'runPass closing'
    const value = document.createElement('b')
    value.textContent = change.amount + '₡'
    closing.append(value)
    const label = document.createElement('span')
    label.className = 'runPassEnd'
    label.dataset.reason = change.reason
    label.textContent = value.textContent + ' ' + motionText(msg(change.reason === 'expired' ? 'Expired' : 'Spent'))
    // At very narrow widths even two lines can crowd the hand button.
    const strip = slot.clientWidth < 39 && slot.closest('.pilot')?.querySelector('.identityReminder')
    if (strip) {
      label.setAttribute('aria-hidden', 'true')
      label.textContent = motionText(msg('Run')) + ' · ' + label.textContent
      strip.append(label)
    } else slot.append(label)
    slot.append(closing)
    paint.push(closing, label)
    moves.push(closing.animate([
      { opacity: 1, transform: 'perspective(185px) rotateX(0)' },
      { opacity: 0, transform: 'perspective(185px) rotateX(86deg)' },
    ], duration(148)))
    moves.push(label.animate([
      { opacity: 0, transform: 'perspective(185px) rotateX(-86deg)' },
      { opacity: 1, transform: 'none', offset: .24 },
      { opacity: 1, transform: 'none', offset: .77 },
      { opacity: 0, transform: 'translateY(4px)' },
    ], { delay: duration(95), duration: duration(655) }))
  }
  return clearFlight(paint, moves, slot)
}

// Follow the outside edge between stacked seats. On a phone the seats
// sit beside each other in either order, so follow the resource row.
export function trailToPass(flight: CreditFlight, from: Anchor, to: Anchor, amount: number) {
  const corp = from.el.closest('.pilot')!.getBoundingClientRect()
  const runner = to.el.closest('.pilot')!.getBoundingClientRect()
  const x = midX(to.box), y = midY(to.box)
  const sy = midY(from.box)
  const stacked = Math.abs(corp.left - runner.left) < 2
  let path: string
  if (stacked) {
    const rail = corp.right + 9, sign = Math.sign(y - sy)
    const lane = y - sign * (to.box.height / 2 + 4)
    path = `M${from.box.right} ${sy} H${rail - 6} l6 ${sign * 6} V${lane - sign * 6} l-6 ${sign * 6} H${x + 7} l-7 ${sign * 7} V${y}`
  } else if (corp.left < runner.left) {
    const gutter = (corp.right + runner.left) / 2
    path = `M${from.box.right} ${sy} H${gutter} V${y - 12} H${x} V${y}`
  } else {
    // From the far seat the direct route would cross the Corp's score.
    path = `M${from.box.left} ${sy} l-12 ${y - sy - 12} H${x} V${y}`
  }
  const { layer, moves } = flight
  moves.push(boardFlash(from.el, { style: 'portrait', color: '#ffc472', ms: 445, peak: .23 }))
  creditTrack(flight, path, 35, 375)
  for (let i = 0; i < Math.min(2, amount); i++) {
    const coin = document.createElement('i')
    coin.textContent = '₡'
    coin.style.offsetPath = 'path("' + path + '")'
    layer.append(coin)
    moves.push(coin.animate([
      { offsetDistance: '0%', opacity: 0 }, { opacity: 1, offset: .16 },
      { opacity: 1, offset: .84 }, { offsetDistance: '100%', opacity: 0 },
    ], { delay: duration(35 + i * 85), duration: duration(340), easing: 'ease-in-out' }))
  }
  const last = boardFlash(to.el, { color: '#effff8', ms: 280, delay: 300, peak: .25 })
  moves.push(last)
  return last
}

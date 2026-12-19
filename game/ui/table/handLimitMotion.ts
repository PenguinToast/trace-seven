import { msg } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { HandLimitMotion } from './boardChanges.ts'
import { cardCue, trailDuration, transfer } from './effectTrail.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { prepareFlight, clearFlight } from './motionLifecycle.ts'

function limitBadge(slot: Element, box: DOMRect, delta: number) {
  // Above this row are credits on desktop and tags on mobile. Stay
  // beside the hand instead, in the gap to the deck or the credit pool.
  const row = slot.closest('.row')
  const pool = row?.querySelector('.runPass') ?? row?.querySelector('.money > span')
  const icon = slot.closest('button')!.querySelector('svg')!.getBoundingClientRect()
  const deck = slot.closest('.zones')?.querySelector('[data-pile=deck] svg')
  const space = pool ? icon.left - pool.getBoundingClientRect().right : (deck?.getBoundingClientRect().left ?? 0) - box.right
  const amount = Math.abs(delta)
  const full = space >= (amount < 10 ? 48 : 55)
  const width = full ? Math.min(space - 5, amount < 10 ? 49 : 56) : amount < 10 ? 20 : 27
  const left = space < width + 4 ? icon.right - width : pool ? icon.left - width - 3 : box.right + 3
  const badge = document.createElement('span')
  badge.textContent = (full ? motionText(msg('Limit')) + ' ' : '') + (delta > 0 ? '+' : '−') + amount
  badge.style.width = width + 'px'
  badge.style.left = Math.max(2, left) + 'px'
  badge.style.top = midY(box) - 10.5 + 'px'
  return badge
}

// Keep the actual count, button and hit target stationary. A cancelled
// animation simply exposes the already-correct denominator and excess.
export function showHandLimit(side: Side, { from, to, source, damageOrdinal }: HandLimitMotion) {
  if (from === to) return
  const table = document.querySelector('.table')
  if (!table || table.hasAttribute('data-seek') || document.documentElement.classList.contains('still')) return
  const slot = Array.from(table.querySelectorAll<HTMLElement>('.pilot.' + side + ' .handLimit'))
    .find(el => el.checkVisibility?.({ visibilityProperty: true }) !== false && el.getClientRects().length)
  if (!slot) return
  slot.dataset.from = String(from)
  return prepareFlight(slot, () => {
    const box = visibleBox(slot)
    if (!box || document.querySelector('dialog[open]')) return
    const cue = cardCue(table, { uid: source?.uid, damageOrdinal })
    const gain = to > from
    const layer = document.createElement('div')
    layer.className = 'effectTrail limitTransfer' + (gain ? ' gain' : '')
    layer.setAttribute('aria-hidden', 'true')
    const badge = limitBadge(slot, box, to - from)
    layer.append(badge)
    const next = slot.firstElementChild!
    const old = document.createElement('span')
    old.className = 'oldLimit'
    old.textContent = String(from)
    old.setAttribute('aria-hidden', 'true')
    slot.append(old)
    table.append(layer)
    const moves: Animation[] = []
    if (cue) transfer(layer, moves, cue.point, { x: midX(box), y: midY(box) }, cue.delay)
    const delay = duration(cue ? cue.delay + trailDuration - 48 : 0)
    const roll = { delay, duration: duration(216), easing: 'ease-out', fill: 'both' } as const
    moves.push(old.animate([{ translate: '0' }, { translate: gain ? '0 100%' : '0 -100%' }], roll),
      next.animate([{ translate: gain ? '0 -100%' : '0 100%' }, { translate: '0' }], roll),
      badge.animate([
        { opacity: 0, scale: .82 }, { opacity: 1, scale: 1, offset: .15 },
        { opacity: 1, offset: .77 }, { opacity: 0, translate: '0 -3px' },
      ], { delay, duration: duration(640) }))
    return clearFlight([layer, old], moves, slot, ...(cue ? [cue.el] : []))
  })
}

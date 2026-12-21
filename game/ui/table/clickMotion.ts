import { motionCard } from './motionText.ts'
import { cards } from '../../catalog.ts'
import type { ClickChange, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cardCue, trailDuration as flight, transfer, type Cue } from './effectTrail.ts'
import type { ClickMotion } from './boardChanges.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll, clearFlight } from './motionLifecycle.ts'
import './clickMotion.css'

const interval = 78

// A single effect can pay and then refund clicks. Attach all labels
// before measuring them, so the whole sequence needs just one layout.
function receipts(layer: HTMLElement, row: HTMLElement, steps: ClickChange[], cues: (Cue | undefined)[]) {
  const badges = steps.map(({ amount, source }, i) => {
    if (!source) return
    const badge = document.createElement('span')
    // A card can trash or forfeit itself as a cost. Use a named endpoint
    // instead of guessing another copy or a hidden pile.
    if (!cues[i]) {
      const name = document.createElement('b')
      name.textContent = motionCard(cards[source.id])
      badge.append(name)
    }
    badge.append((amount > 0 ? '+' : '−') + Math.abs(amount))
    badge.append(row.querySelector('.clickIcon svg')!.cloneNode(true))
    layer.append(badge)
    return badge
  })
  const sizes = badges.map(b => b?.getBoundingClientRect())
  const table = layer.parentElement!
  const pip = row.getBoundingClientRect()
  const seat = row.closest('.pilot')!.getBoundingClientRect()
  const arena = table.querySelector('.arena')!.getBoundingClientRect()
  const beside = arena.left >= seat.right
  const hit = visibleBox(table.querySelector('.hitRegion .hitCard'))
  return badges.map((badge, i) => {
    if (!badge) return
    const { width, height } = sizes[i]!
    const cue = cues[i]
    const card = steps[i].amount < 0 && cue?.point
    // Keep the trail to the portrait. Settle the cost on the spent clocks
    // below it, clear of the new face's reminder and the ability button.
    const identity = card && cue?.el.matches('.ident')
    const x = identity ? midX(pip) : card ? card.x : beside ? arena.left + 6 + width / 2 : midX(pip)
    const y = identity ? midY(pip) : card ? card.y + 22 : beside ? midY(pip) : arena.top + height / 2 + 4
    const right = identity ? seat.right : card ? innerWidth : arena.right
    const left = Math.max(4, Math.min(right - width - 4, x - width / 2))
    const edge = !card && hit && left < hit.right + 4 && left + width > hit.left - 4 ? hit.bottom + 5 : 4
    const top = Math.max(4, Math.min(innerHeight - height - 4, Math.max(edge, y - height / 2)))
    badge.style.left = left + 'px'
    badge.style.top = top + 'px'
    return { badge, point: { x: left + width / 2, y: top + height / 2 } }
  })
}

// The seat and dock can fit different numbers of clocks. A numeric
// counter sends and receives every click at its single clock.
function clocks(row: HTMLElement) {
  const number = row.querySelector<HTMLElement>('.clickNumber')!
  return getComputedStyle(number).display === 'none'
    ? [...row.querySelectorAll<HTMLElement>('.clickSlot')]
    : [number.querySelector<HTMLElement>('.clickIcon')!]
}

// The real tracker and accessible count update with the command.
function ripple(slot: HTMLElement, gain: boolean, delay: number, moves: Animation[]) {
  const light = document.createElement('span')
  light.className = 'clickRipple'
  light.dataset.motionLayer = ''
  // Several clicks may land on the same clock. Don't let a later flash
  // cover the earlier ones while it waits for its turn.
  const fill = slot.querySelector('.clickRipple') ? 'none' : 'backwards'
  const core = document.createElement('i'), ring = document.createElement('i')
  light.append(core, ring)
  slot.append(light)
  const timing = { delay: duration(delay), duration: duration(245) }
  if (!gain) {
    // Fade the side color off the white core without repainting its glow every frame.
    const tint = core.appendChild(document.createElement('span'))
    moves.push(tint.animate([{ opacity: 1 }, { opacity: 0 }], { ...timing, fill: 'both' }))
  }
  moves.push(core.animate(gain ? [
    { opacity: 0, scale: .18 }, { opacity: 1, scale: 1.38, offset: .39 }, { opacity: 0, scale: 1 },
  ] : [
    { opacity: 1, scale: 1 }, { opacity: 1, scale: 1.25, offset: .18 },
    { opacity: 0, scale: .16, offset: .72 }, { opacity: 0 },
  ], { ...timing, fill }))
  moves.push(ring.animate([
    { opacity: 0, scale: gain ? 2.45 : .88 }, { opacity: 1, offset: .23 },
    { opacity: 0, scale: gain ? 1 : 2.42 },
  ], timing))
  if (gain) moves.push(slot.firstElementChild!.animate([
    { opacity: .34 }, { opacity: 1, offset: .42 }, {},
  ], { ...timing, fill }))
  return light
}

export function prepareClicks(side: Side, { from, to, effects }: ClickMotion) {
  if (document.documentElement.classList.contains('still')) return
  // Imported and fast-forwarded positions can span far more than a
  // turn's worth of clicks. Always bound the number of moving parts.
  if ((effects?.reduce((sum, step) => sum + Math.abs(step.amount), 0) ?? Math.abs(to - from)) > 10) return
  const table = document.querySelector('.table')
  const row = table?.querySelector<HTMLElement>('.pilot.' + side + ' .clickPips')
  if (!table || !row || table.hasAttribute('data-seek')) return
  // Resolve the visible clocks with the other readouts before mounting
  // their animations. Card transfers still wait for the board to pan.
  const read = () => {
    if (row.checkVisibility?.({ visibilityProperty: true }) === false) return
    const slots = clocks(row)
    if (!slots.length) return
    // Only the persistent seat receives card transfers and receipts.
    // Mirror its timing on the turn header while that counter is present.
    const mirror = table.querySelector<HTMLElement>('.clickCount[data-click-side=' + side + '] .clickPips')
    const copies = mirror && clocks(mirror)
    return { slots, copies }
  }
  const initial = effects ? undefined : read()
  const start = () => {
    const clocks = effects ? read() : initial
    if (!clocks) return
    const { slots, copies } = clocks
    const moves: Animation[] = []
    const nodes: Element[] = []
    const anchors: Element[] = [row]
    let delay = 0
    const steps = effects ?? [{ side, before: from, amount: to - from }]
    const canFly = effects?.some(step => step.source) && !document.querySelector('dialog[open]') && visibleBox(row)
    // Measure once before adding flashes, labels or travelling copies.
    const boxes = canFly ? slots.map(slot => slot.getBoundingClientRect()) : []
    const cues = canFly ? steps.map(step => step.source && cardCue(table, step.source)) : []
    const layer = canFly ? document.createElement('div') : undefined
    if (layer) {
      layer.className = 'clickTransfer effectTrail ' + side
      layer.setAttribute('aria-hidden', 'true')
      nodes.push(layer)
      table.append(layer)
    }
    const labels = layer ? receipts(layer, row, steps, cues) : []
    for (const [i, { amount, before }] of steps.entries()) {
      const gain = amount > 0
      const count = Math.abs(amount)
      const cue = cues[i]
      if (cue) anchors.push(cue.el)
      delay = Math.max(delay, cue?.delay ?? 0)
      const label = labels[i]
      if (label) moves.push(label.badge.animate([
        { opacity: 0, translate: '0 5px', scale: .84 }, { opacity: 1, translate: '0', scale: 1, offset: .16 },
        { opacity: 1, offset: .71 }, { opacity: 0, translate: '0 -4px' },
      ], { duration: duration(cue ? 468 : 690), delay: duration(delay + (cue ? flight - 30 : 0)) }))
      const card = cue?.point ?? label?.point
      for (let n = 0; n < count; n++) {
        const index = gain ? before + n : before - 1 - n
        const position = Math.min(index, slots.length - 1)
        const slot = slots[position]
        if (!slot) continue
        const time = delay + n * interval
        if (layer && card) {
          const box = boxes[position]
          const pip = { x: midX(box), y: midY(box) }
          transfer(layer, moves, gain ? card : pip, gain ? pip : card, time)
        }
        const at = time + (card && gain ? flight - 28 : 0)
        nodes.push(ripple(slot, gain, at, moves))
        const copy = copies?.[Math.min(index, copies.length - 1)]
        if (copy) nodes.push(ripple(copy, gain, at, moves))
      }
      delay += count * interval + (card ? flight : 0)
    }
    if (!moves.length) {
      layer?.remove()
      return
    }
    return clearFlight(nodes, moves, ...anchors)
  }
  return effects ? () => afterBoardScroll(row, start) : start
}

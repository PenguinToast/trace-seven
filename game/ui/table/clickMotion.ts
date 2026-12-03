import { cards } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { agendaOrigins } from './agendaArc.ts'
import type { ClickMotion } from './boardChanges.ts'
import { afterBoardScroll, clearFlight, midX, midY, visibleBox } from './motionElements.ts'
import './clickMotion.css'

type Point = { x: number; y: number }
type Cue = { point: Point; el: Element; delay: number }

// Only target this copy. An agenda's destination and an event's hand
// position are both wrong while the enlarged face is on screen.
function cardCue(table: Element, uid: string, id: string): Cue | undefined {
  const key = '"' + CSS.escape(uid) + '"'
  const arc = table.querySelector('.agendaArc[data-agenda=' + key + ']')
  const origin = arc && agendaOrigins.get(arc)
  if (arc && origin) return { point: origin, el: arc, delay: origin.delay }
  const flash = table.querySelector<HTMLElement>('.flash[data-play-uid=' + key + ']')
  if (flash) return { point: { x: flash.offsetLeft, y: flash.offsetTop }, el: flash, delay: 208 }
  for (const el of table.querySelectorAll('.arena .face[data-uid=' + key + '], .scoreTray [data-uid=' + key +
      '], .hostTab[data-hosting~=' + key + '], .accessCard[data-uid=' + key + ']')) {
    const box = visibleBox(el)
    if (!box) continue
    const x = midX(box), y = midY(box)
    if (el.contains(document.elementFromPoint(x, y))) return { point: { x, y }, el, delay: 0 }
  }
  // Damage can replace the play reveal. The receipt already names the
  // card, so send the clicks from there without printing its name twice.
  const hit = table.querySelector('.hitRegion [data-hit-source="' + CSS.escape(id) + '"]')
  const box = visibleBox(hit)
  if (hit && box) return { point: { x: midX(box), y: box.top }, el: hit, delay: 60 }
}

const flight = 300
const interval = 78

function transfer(layer: HTMLElement, moves: Animation[], from: Point, to: Point, delay: number) {
  const dx = to.x - from.x, dy = to.y - from.y
  const distance = Math.max(1, Math.hypot(dx, dy))
  let bend = Math.min(47, distance * .16) / distance
  // The rightmost remote can sit directly below the tracker on a phone.
  const mx = (from.x + to.x) / 2 + dy * bend, my = (from.y + to.y) / 2 - dx * bend
  if (mx < 12 || mx > innerWidth - 12 || my < 12 || my > innerHeight - 12) bend = -bend
  // Sample the arc once. A short, tapering tail follows the same path
  // using compositor transforms, even when the seats are side by side.
  const frames = Array.from({ length: 13 }, (_, i) => {
    const t = i / 12, bow = 4 * t * (1 - t) * bend
    const x = from.x + dx * t + dy * bow
    const y = from.y + dy * t - dx * bow
    return { translate: `${x}px ${y}px`, opacity: Math.min(1, 12 * t, 12 * (1 - t)) }
  })
  for (const [i, scale] of [1, .72, .48, .27].entries()) {
    const light = document.createElement('i')
    light.style.scale = String(scale)
    layer.append(light)
    moves.push(light.animate(frames, { delay: duration(delay + i * 9), duration: duration(flight) }))
  }
}

function receipt(layer: HTMLElement, moves: Animation[], row: HTMLElement, cue: Cue | undefined,
  amount: number, id: string, delay: number) {
  const badge = document.createElement('span')
  // The card can trash or forfeit itself as a cost. Give the motion a
  // named endpoint instead of guessing another copy or a hidden pile.
  if (!cue) {
    const name = document.createElement('b')
    name.textContent = cards[id].title
    badge.append(name)
  }
  badge.append((amount > 0 ? '+' : '−') + Math.abs(amount))
  layer.append(badge)
  const { width, height } = badge.getBoundingClientRect()
  const pip = row.getBoundingClientRect()
  const seat = row.closest('.pilot')!.getBoundingClientRect()
  const arena = layer.parentElement!.querySelector('.arena')!.getBoundingClientRect()
  const beside = arena.left >= seat.right
  const atCard = cue && amount < 0
  const x = atCard ? cue.point.x : beside ? arena.left + 6 + width / 2 : midX(pip)
  const y = atCard ? cue.point.y + 22 : beside ? midY(pip) : arena.top + height / 2 + 4
  const right = atCard ? innerWidth : arena.right
  const left = Math.max(4, Math.min(right - width - 4, x - width / 2))
  const hit = !atCard && visibleBox(layer.parentElement!.querySelector('.hitRegion .hitCard'))
  const edge = hit && left < hit.right + 4 && left + width > hit.left - 4 ? hit.bottom + 5 : 4
  const top = Math.max(4, Math.min(innerHeight - height - 4, Math.max(edge, y - height / 2)))
  badge.style.left = left + 'px'
  badge.style.top = top + 'px'
  moves.push(badge.animate([
    { opacity: 0, translate: '0 5px', scale: .84 }, { opacity: 1, translate: '0', scale: 1, offset: .16 },
    { opacity: 1, offset: .71 }, { opacity: 0, translate: '0 -4px' },
  ], { duration: duration(cue ? 468 : 690), delay: duration(delay + (cue ? flight - 30 : 0)) }))
  return { x: left + width / 2, y: top + height / 2 }
}

// The real diamonds and accessible count update with the command.
// Light only the slots that changed. No board measurements for ordinary clicks.
function ripple(slot: HTMLElement, gain: boolean, delay: number, overflow: number, moves: Animation[]) {
  const light = document.createElement('span')
  light.className = 'clickRipple'
  if (overflow) light.style.translate = overflow * 100 + '%'
  const core = document.createElement('i'), ring = document.createElement('i')
  light.append(core, ring)
  slot.append(light)
  const timing = { delay: duration(delay), duration: duration(245) }
  moves.push(core.animate(gain ? [
    { opacity: 0, scale: .18 }, { opacity: 1, scale: 1.38, offset: .39 }, { opacity: 0, scale: 1 },
  ] : [
    { opacity: 1, scale: 1, background: 'var(--c)' }, { opacity: 1, scale: 1.25, offset: .18 },
    { opacity: 0, scale: .16, offset: .72 }, { opacity: 0 },
  ], { ...timing, fill: 'backwards' }))
  moves.push(ring.animate([
    { opacity: 0, scale: gain ? 2.45 : .88 }, { opacity: 1, offset: .23 },
    { opacity: 0, scale: gain ? 1 : 2.42 },
  ], timing))
  if (gain) moves.push(slot.firstElementChild!.animate([
    { opacity: .34 }, { opacity: 1, offset: .42 }, {},
  ], { ...timing, fill: 'backwards' }))
  return light
}

export function showClicks(side: Side, { from, to, effects }: ClickMotion) {
  if (document.documentElement.classList.contains('still')) return
  // Imported and fast-forwarded positions can span far more than a
  // turn's worth of clicks. Always bound the number of moving parts.
  if ((effects?.reduce((sum, step) => sum + Math.abs(step.amount), 0) ?? Math.abs(to - from)) > 10) return
  const table = document.querySelector('.table')
  const row = table?.querySelector<HTMLElement>('.pilot.' + side + ' .clickPips')
  if (!table || !row || table.hasAttribute('data-seek') || row.checkVisibility?.({ visibilityProperty: true }) === false) return
  const start = () => {
    const slots = [...row.querySelectorAll<HTMLElement>('.clickSlot')]
    if (!slots.length) return
    const moves: Animation[] = []
    const nodes: Element[] = []
    const anchors: Element[] = [row]
    let delay = 0
    const steps = effects ?? [{ side, before: from, amount: to - from }]
    const canFly = effects && !document.querySelector('dialog[open]') && visibleBox(row)
    const layer = canFly && document.createElement('div')
    if (layer) {
      layer.className = 'clickTransfer ' + side
      layer.setAttribute('aria-hidden', 'true')
      nodes.push(layer)
      table.append(layer)
    }
    const usual = side === 'corp' ? 3 : 4
    const shift = Math.max(usual, to) - Math.max(usual, from)
    for (const { amount, source, before } of steps) {
      const gain = amount > 0
      const count = Math.abs(amount)
      const cue = layer && source ? cardCue(table, source.uid, source.id) : undefined
      if (cue) anchors.push(cue.el)
      delay = Math.max(delay, cue?.delay ?? 0)
      const badge = layer && source && receipt(layer, moves, row, cue, amount, source.id, delay)
      const card = cue?.point ?? badge
      for (let n = 0; n < count; n++) {
        const index = gain ? before + n : before - 1 - n
        const slot = slots[Math.min(index, slots.length - 1)]
        if (!slot) continue
        const overflow = Math.max(0, index - slots.length + 1)
        const time = delay + n * interval
        if (layer && card) {
          const box = slot.getBoundingClientRect()
          const pip = { x: midX(box) + (overflow + (gain ? 0 : shift)) * box.width, y: midY(box) }
          transfer(layer, moves, gain ? card : pip, gain ? pip : card, time)
        }
        nodes.push(ripple(slot, gain, time + (card && gain ? flight - 28 : 0), overflow, moves))
      }
      delay += count * interval + (card ? flight : 0)
    }
    if (shift) moves.push(row.animate([{ translate: shift * .84 + 'em' }, { translate: '0' }],
      { duration: duration(188), easing: 'ease-out' }))
    if (!moves.length) return
    return clearFlight(nodes, moves, ...anchors)
  }
  return effects ? afterBoardScroll(row, start) : start()
}

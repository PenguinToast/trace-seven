import { receiptKey } from '../../engine/recordedLinks.ts'
import type { EventRef } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { agendaOrigins } from './agendaArc.ts'
import { installedSelector, midX, midY, svgNS, visibleBox } from './motionElements.ts'
import './effectTrail.css'

type Point = { x: number; y: number }
export type Cue = { point: Point; el: Element; delay: number }

// Only target this copy. An agenda's destination and an event's hand
// position are both wrong while the enlarged face is on screen.
function visibleCard(table: Element, uid: string): Cue | undefined {
  const key = '"' + CSS.escape(uid) + '"'
  const arc = table.querySelector('.agendaArc[data-agenda=' + key + ']')
  const origin = arc && agendaOrigins.get(arc)
  if (arc && origin) return { point: origin, el: arc, delay: origin.delay }
  const flash = table.querySelector<HTMLElement>('.flash[data-play-uid=' + key + ']')
  if (flash) return { point: { x: flash.offsetLeft, y: flash.offsetTop }, el: flash, delay: 208 }
  for (const el of table.querySelectorAll('.arena ' + installedSelector(uid) + ', .scoreTray [data-uid=' + key +
      '], :is(.accessCard, .ident)[data-uid=' + key + ']')) {
    const box = visibleBox(el)
    if (!box) continue
    const x = midX(box), y = midY(box)
    if (el.contains(document.elementFromPoint(x, y))) return { point: { x, y }, el, delay: 0 }
  }
}

export function cardCue(table: Element, { uid, damageEvent }: { uid?: string; damageEvent?: EventRef }): Cue | undefined {
  const card = uid ? visibleCard(table, uid) : undefined
  if (card || damageEvent === undefined) return card
  // The card may have left play. Only the exact damage entry can
  // replace its visible slot as an origin.
  const hit = table.querySelector('.hitRegion [data-hit-event="' + CSS.escape(receiptKey(damageEvent)!) + '"]')
  const box = visibleBox(hit)
  if (hit && box) return { point: { x: midX(box), y: box.top }, el: hit, delay: 60 }
}

export const trailDuration = 300

export function transfer(layer: HTMLElement, moves: Animation[], from: Point, to: Point, delay: number, head?: HTMLElement) {
  const dx = to.x - from.x, dy = to.y - from.y
  const distance = Math.max(1, Math.hypot(dx, dy))
  let bend = Math.min(47, distance * .16) / distance
  if (head && dx < 0) bend = -bend // Bow above the other counter badges in either direction.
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
    const light = !i && head ? head : document.createElement('i')
    light.style.scale = String(scale)
    layer.append(light)
    moves.push(light.animate(frames, { delay: duration(delay + i * 9), duration: duration(trailDuration) }))
  }
  // Leave a faint line between the copies for as long as the token
  // travels. Fade the fixed curve as a unit, without repainting dashes.
  if (head) {
    const svg = document.createElementNS(svgNS, 'svg')
    const arc = document.createElementNS(svgNS, 'path')
    const x = from.x + dx / 2 + 2 * dy * bend, y = from.y + dy / 2 - 2 * dx * bend
    const left = Math.min(from.x, x, to.x) - 2, top = Math.min(from.y, y, to.y) - 2
    const width = Math.max(from.x, x, to.x) - left + 2, height = Math.max(from.y, y, to.y) - top + 2
    Object.assign(svg.style, { left: left + 'px', top: top + 'px', width: width + 'px', height: height + 'px' })
    svg.setAttribute('viewBox', [left, top, width, height].join(' '))
    arc.setAttribute('d', `M${from.x},${from.y} Q${x},${y} ${to.x},${to.y}`)
    svg.append(arc)
    layer.append(svg)
    moves.push(svg.animate([{ opacity: 0 }, { opacity: .8, offset: .19 }, { opacity: .8, offset: .82 }, { opacity: 0 }],
      { delay: duration(delay), duration: duration(trailDuration) }))
  }
}

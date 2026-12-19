import { duration } from '../animationSpeed.ts'
import { agendaOrigins } from './agendaArc.ts'
import { installedSelector, midX, midY, visibleBox } from './motionElements.ts'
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

export function cardCue(table: Element, { uid, damageOrdinal }: { uid?: string; damageOrdinal?: number }): Cue | undefined {
  const card = uid ? visibleCard(table, uid) : undefined
  if (card || damageOrdinal === undefined) return card
  // The card may have left play. Only the exact damage entry can
  // replace its visible slot as an origin.
  const hit = table.querySelector('.hitRegion [data-hit-ordinal="' + damageOrdinal + '"]')
  const box = visibleBox(hit)
  if (hit && box) return { point: { x: midX(box), y: box.top }, el: hit, delay: 60 }
}

export const trailDuration = 300

export function transfer(layer: HTMLElement, moves: Animation[], from: Point, to: Point, delay: number) {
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
    moves.push(light.animate(frames, { delay: duration(delay + i * 9), duration: duration(trailDuration) }))
  }
}

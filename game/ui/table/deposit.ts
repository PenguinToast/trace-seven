import { duration } from '../animationSpeed.ts'
import type { CardPayout } from './changeSummary.ts'
import { midX, midY, svgNS, visibleBox } from './motionElements.ts'
import './deposit.css'

type Anchor = { el: Element; box: DOMRect }
type Flight = { layer: HTMLElement; svg: SVGSVGElement; moves: Animation[] }
type Point = { x: number; y: number }

export const depositArrival = 412
const merge = 210

// A stacked copy's counter stays exposed even when its artwork is covered.
// A final withdrawal can instead be leaving for the Heap, Archives or HQ.
function origin(arena: Element, uid: string, prior?: DOMRect): Anchor | undefined {
  const key = CSS.escape(uid)
  const el = arena.querySelector('.face[data-uid="' + key + '"], .hostTab[data-hosting~="' + key + '"]')
  if (!el) {
    const area = arena.getBoundingClientRect()
    if (prior && prior.width && midX(prior) >= area.left && midX(prior) < area.right &&
        midY(prior) >= area.top && midY(prior) < area.bottom) return { el: arena, box: prior }
    return
  }
  for (const part of [el.querySelector('.token[data-stat="credit"]'), el]) {
    const box = part?.getBoundingClientRect()
    if (box?.width && el.contains(document.elementFromPoint(midX(box), midY(box)))) return { el, box }
  }
}

// Each track has a faint fixed rail and a short bright packet. All the
// branches arrive together regardless of their length or the payout size.
function track({ svg, moves }: Flight, d: string, start: number, end: number) {
  for (const [kind, width] of [['rail', 1], ['glow', 5], ['core', 1.7]] as const) {
    const path = document.createElementNS(svgNS, 'path')
    path.classList.add(kind)
    path.setAttribute('d', d)
    path.setAttribute('pathLength', '100')
    path.setAttribute('stroke-width', String(width))
    svg.append(path)
    if (kind === 'rail') {
      moves.push(path.animate([
        { opacity: 0 }, { opacity: .46, offset: .21 }, { opacity: .46, offset: .72 }, { opacity: 0 },
      ], duration(550)))
    } else {
      const opacity = kind === 'glow' ? .33 : 1
      moves.push(path.animate([
        { strokeDashoffset: 31, opacity: 0 }, { opacity, offset: .09 },
        { opacity, offset: .89 }, { strokeDashoffset: -100, opacity: 0 },
      ], { delay: duration(start), duration: duration(end - start) }))
    }
  }
}

// Leave the counter on a short diagonal, then join the shared rail along
// the edge of the player panel. Transpose the route for portrait layouts.
function branch(box: DOMRect, to: Point, beside: boolean, lane: number) {
  const x = midX(box), y = midY(box)
  const start = 'M' + x + ' ' + y
  const end = ' L' + to.x + ' ' + to.y
  // Fan out below a row of counters. A shared straight line through the
  // counters makes the rightmost copy look like it paid through the left.
  if (beside) {
    const drop = Math.min(13 + lane * 6, (x - to.x) / 3, innerHeight - y - 4)
    const bend = Math.min(52, Math.abs(to.y - y - drop), (x - to.x - drop) / 2)
    return start + ' l' + -drop + ' ' + drop + ' H' + (to.x + bend) +
      ' L' + to.x + ' ' + (y + drop + Math.sign(to.y - y - drop) * bend) + end
  }
  const dx = Math.sign(to.x - x) * Math.min(21, Math.abs(to.x - x) / 2, (y - to.y) / 3)
  const elbow = Math.min(31, Math.abs(to.x - x - dx), (y - to.y) / 2)
  return start + ' l' + dx + ' ' + -Math.abs(dx) + ' V' + (to.y + elbow) +
    ' L' + (x + dx + Math.sign(dx) * elbow) + ' ' + to.y + end
}

export function animateDeposit(flight: Flight, pool: Anchor, deposits: CardPayout[], origins: ReadonlyMap<string, DOMRect>) {
  const { layer, moves } = flight
  const arena = layer.parentElement!.querySelector('.arena')!
  const seat = pool.el.closest('.pilot')!
  const badge = document.createElement('span')
  badge.className = 'depositGain'
  badge.textContent = '+' + deposits.reduce((sum, d) => sum + d.amount, 0) + '₡'
  layer.append(badge)

  const row = pool.el.closest('.row')!.getBoundingClientRect()
  const bounds = seat.getBoundingClientRect(), mat = arena.getBoundingClientRect()
  const beside = mat.left >= bounds.right
  const money = pool.el.parentElement!.getBoundingClientRect()
  const next = visibleBox(seat.querySelector('.seatHand svg')) ?? visibleBox(seat.querySelector('.clicks'))
  const room = (next?.left ?? row.right) - money.right
  if (room < 52 || row.height < 30) badge.dataset.small = ''
  const { width, height } = badge.getBoundingClientRect()
  // A large withdrawal or extra run credits can fill the last gap on a
  // phone. Borrow the reminder strip as we do for identity abilities.
  const strip = room < width + 2 && visibleBox(seat.querySelector('.identityReminder'))
  if (strip) {
    badge.dataset.strip = ''
    const name = document.createElement('span')
    name.textContent = deposits.length === 1 ? deposits[0].source : deposits.length + ' cards'
    badge.prepend(name)
    badge.style.width = strip.width + 'px'
    badge.style.height = strip.height + 'px'
  }
  const x = strip ? midX(strip) : money.right + Math.min(56, room / 2)
  const y = strip ? midY(strip) : midY(pool.box)
  badge.style.left = (strip ? strip.left : x - width / 2) + 'px'
  badge.style.top = (strip ? strip.top : y - height / 2) + 'px'
  const join = beside ? { x: mat.left + 12, y: row.bottom + 3 } : { x: bounds.left + 4, y: mat.top + 9 }
  const sources: Anchor[] = []
  for (const { uid } of deposits) {
    const source = origin(arena, uid, origins.get(uid))
    if (source) sources.push(source)
    if (sources.length === 6) break
  }
  const anchors = sources.map(s => s.el)
  for (const [i, { box }] of sources.entries()) track(flight, branch(box, join, beside, i), 42, merge + 20)
  // Even a scrolled-away source has a public receipt. Start at its line
  // when possible and keep the total next to the actual credit pool.
  if (!anchors.length) {
    const line = seat.querySelector('[data-credit-source="' + CSS.escape(deposits[0].uid) + '"]')
    const box = visibleBox(line)
    if (line && box) {
      join.x = box.left
      join.y = midY(box)
      anchors.push(line)
    }
  }
  const floor = row.bottom + 2
  const elbow = beside ? { x: x + 12, y: floor } : { x: join.x, y: floor }
  const target = strip ? { x: midX(pool.box), y: midY(pool.box) } : { x, y }
  const bend = Math.sign(target.x - elbow.x) * Math.min(11, Math.abs(target.x - elbow.x))
  track(flight, 'M' + join.x + ' ' + join.y + ' L' + elbow.x + ' ' + elbow.y +
    ' H' + (target.x - bend) + ' L' + target.x + ' ' + (floor - 10) + ' V' + target.y, merge - 26, depositArrival + 20)
  const offset = (a: number, b: number) => (a - x) + 'px ' + (b - y) + 'px'
  const travel = beside && !strip
  const last = badge.animate([
    { opacity: 0, translate: travel ? offset(join.x, join.y) : '0 6px', scale: .72 },
    { opacity: 1, translate: travel ? offset(elbow.x, elbow.y) : '0 3px', scale: .95, offset: .16 },
    { opacity: 1, translate: '0', scale: travel ? 1.07 : 1, offset: .34 },
    { scale: 1, offset: .44 }, { opacity: 1, translate: '0', offset: .73 },
    { opacity: 0, translate: '0 -4px' },
  ], { duration: duration(600), delay: duration(merge - 2) })
  moves.push(last)
  return { last, anchors }
}

import type { SubroutineBreak } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { animateHalo } from './iceRez.ts'

const svgNS = 'http://www.w3.org/2000/svg'
const midX = (r: DOMRect) => r.left + r.width / 2
const midY = (r: DOMRect) => r.top + r.height / 2

// On small boards either end can be in a scrolled-away part of the
// rig, server or decision panel. Never draw a line to a different card.
function visibleBox(el: Element | null) {
  if (!el) return
  const box = el.getBoundingClientRect()
  const inside = (r: DOMRect) => midX(box) >= r.left && midX(box) < r.right &&
    midY(box) >= r.top && midY(box) < r.bottom
  if (!box.width || !inside(new DOMRect(0, 0, innerWidth, innerHeight))) return
  for (const selector of ['.rig, .serverrow, .task', '.arena, .desk']) {
    const parent = el.closest(selector)
    if (parent && !inside(parent.getBoundingClientRect())) return
  }
  return box
}

function wash(row: Element, delay: number, moves: Animation[]) {
  moves.push(row.querySelector('.subSheen')!.animate([
    { opacity: 0, scale: '.1 1' }, { opacity: 1, scale: '1 1', offset: .33 }, { opacity: 0 },
  ], { duration: duration(220), delay: duration(delay), easing: 'ease-out' }))
}

export function lightSubs(ice: string, delay: number, moves: Animation[]) {
  const rows = document.querySelectorAll('.task[data-ice="' + CSS.escape(ice) + '"] .subRow:not(.wasBroken, .wasFired)')
  rows.forEach((row, i) => wash(row, delay + Math.min(i, 4) * 31, moves))
}

function trace(svg: SVGSVGElement, moves: Animation[], d: string, delay: number, ms: number) {
  for (const width of [7, 2]) {
    const path = document.createElementNS(svgNS, 'path')
    path.setAttribute('d', d)
    path.setAttribute('pathLength', '100')
    path.setAttribute('stroke-width', String(width))
    svg.append(path)
    const opacity = width > 2 ? .24 : 1
    moves.push(path.animate([
      { strokeDashoffset: 100, opacity: 0 },
      { strokeDashoffset: 75, opacity, offset: .15 },
      { strokeDashoffset: 0, opacity, offset: .57 },
      { strokeDashoffset: -100, opacity: 0 },
    ], { duration: duration(ms), delay: duration(delay) }))
  }
}

export function animateBreak(hit: SubroutineBreak, moves: Animation[]) {
  const card = (uid: string) => document.querySelector('.arena .face[data-uid="' + CSS.escape(uid) + '"]')
  const ice = card(hit.ice.uid)
  const source = hit.ice.uid !== hit.source.uid ? card(hit.source.uid) : null
  const panel = document.querySelector('.task[data-ice="' + CSS.escape(hit.ice.uid) + '"]')
  const target = visibleBox(ice)
  const start = visibleBox(source)
  const rows = hit.indices.flatMap(index => {
    const row = panel?.querySelector('.wasBroken[data-sub="' + index + '"]')
    if (!row) return []
    const mark = row.querySelector('.subNumber')!
    const badge = visibleBox(mark)
    return badge ? [{ row, mark, badge, box: row.getBoundingClientRect() }] : []
  })
  const edge = panel?.getBoundingClientRect().left ?? 0

  if (start) animateHalo(source!, '#73f5d7', 0, moves)
  if (target) animateHalo(ice!, '#73f5d7', start ? 82 : 0, moves)
  if (!(start && target) && !rows.length) return

  const svg = document.createElementNS(svgNS, 'svg')
  svg.classList.add('breakSignal')
  svg.setAttribute('aria-hidden', 'true')
  document.querySelector('.table')!.append(svg)
  if (start && target) {
    const up = midY(start) > midY(target)
    trace(svg, moves, `M${midX(start)} ${up ? start.top : start.bottom} L${midX(target)} ${up ? target.bottom : target.top}`, 15, 175)
  }
  rows.forEach(({ row, mark, badge, box }, i) => {
    const x = midX(badge), y = midY(badge)
    const offset = (start ? 86 : 0) + Math.min(i, 4) * 27
    if (target) {
      const gutter = Math.max(4, edge - 6)
      // Run along the edge of the ice bank, clear of neighboring cards.
      const below = y > midY(target)
      const edgeY = below ? target.bottom : target.top
      trace(svg, moves, `M${midX(target)} ${edgeY} v${below ? 6 : -6} H${gutter} V${y} H${badge.left}`, offset, 178)
    }
    const impact = offset + (target ? 92 : 0)
    wash(row, impact, moves)
    moves.push(mark.animate([
      { scale: .76 }, { scale: 1.3, color: 'white', offset: .4 }, { scale: 1 },
    ], { delay: duration(impact), duration: duration(185), easing: 'ease-out' }))
    const sparks = `M${x - 7} ${y + 6}l14 -12 m2 -3l5 -6 M${x - 9} ${y + 9}l-6 5 M${x - 8} ${y - 9}l-5 -6 M${x + 9} ${y + 8}l6 5`
    trace(svg, moves, sparks, impact, 145)
    trace(svg, moves, `M${badge.right + 8} ${box.bottom - 2}h14 l5 -4 3 5 6 -1 H${box.right - 6}`, impact + 10, 165)
  })

  // Coordinates last only for this layout. Release the overlay when
  // the last stroke finishes or the player moves on; no input waits.
  const listeners = new AbortController()
  const clear = () => {
    listeners.abort()
    svg.remove()
  }
  const last = moves.at(-1)!
  last.oncancel = last.onfinish = clear
  for (const name of ['scroll', 'resize', 'pointerdown', 'keydown'])
    window.addEventListener(name, clear, { signal: listeners.signal, capture: true })
}

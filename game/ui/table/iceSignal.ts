import type { SubroutineBreak } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { animateHalo } from './iceRez.ts'
import { tether } from './runTether.ts'
import { installedSelector, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { appendEffect, clearOnInteraction } from './motionLifecycle.ts'

function wash(row: Element, delay: number, moves: Animation[]) {
  moves.push(row.querySelector('.subSheen')!.animate([
    { opacity: 0, scale: '.1 1' }, { opacity: 1, scale: '1 1', offset: .33 }, { opacity: 0 },
  ], { duration: duration(220), delay: duration(delay), easing: 'ease-out' }))
}

export function lightSubs(ice: string, delay: number, moves: Animation[]) {
  const rows = document.querySelectorAll('.task[data-ice="' + CSS.escape(ice) + '"] .subRow:not(.wasBroken, .wasFired)')
  rows.forEach((row, i) => wash(row, delay + Math.min(i, 4) * 31, moves))
}

export function animateBreak(hit: SubroutineBreak, moves: Animation[], delay: number) {
  const ice = document.querySelector('.arena .icebank .face[data-uid="' + CSS.escape(hit.ice.uid) + '"]')
  // Hosted breakers fire from their tab. A trojan on this very ice
  // already lights its socket and needs no trail back onto its own host.
  const tool = hit.ice.uid !== hit.source.uid
    ? document.querySelector('.arena ' + installedSelector(hit.source.uid)) : null
  const source = tool?.parentElement?.contains(ice) ? null : tool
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

  const iceAt = delay + (start ? 82 : 0)
  const rowAt = delay + (start ? 86 : 0)
  const impactMs = duration(target ? iceAt : rows.length ? rowAt : start ? delay : 0)
  if (start) animateHalo(source!, '#73f5d7', delay, moves)
  if (target) animateHalo(ice!, '#73f5d7', iceAt, moves)
  if (!(start && target) && !rows.length) return impactMs

  const svg = document.createElementNS(svgNS, 'svg')
  svg.classList.add('breakSignal')
  svg.setAttribute('aria-hidden', 'true')
  appendEffect(document.querySelector('.table')!, svg)
  if (start && target) tether(svg, moves, start, target, 175, delay)
  rows.forEach(({ row, mark, badge, box }, i) => {
    const x = midX(badge), y = midY(badge)
    const offset = rowAt + Math.min(i, 4) * 27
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

  clearOnInteraction(moves.at(-1)!, () => svg.remove())
  return impactMs
}

import type { RunStart } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, svgNS, visibleBox } from './motionElements.ts'

function origin(table: Element, start: RunStart) {
  const card = start.sourceUid && table.querySelector(
    ':is(.arena, .pilot) [data-uid="' + CSS.escape(start.sourceUid) + '"]')
  if (card) {
    const box = visibleBox(card.querySelector('.avatar')) ?? visibleBox(card)
    if (box) return box
  }
  // A run event may already have left the hand, or the rig may be scrolled
  // away. Never substitute a different installed copy of the same card.
  const play = start.sourceId && table.querySelector(
    '.flash[data-compact][data-play-id="' + CSS.escape(start.sourceId) + '"]')
  const runner = table.querySelector('.pilot.runner .ident')
  return (play && visibleBox(play)) || visibleBox(runner?.querySelector('.avatar')) || visibleBox(runner)
}

// The marker is already at the real position. Only the light travels.
// Wait for the table to reveal the right server before measuring endpoints.
export function animateRunStart(start: RunStart) {
  const site = document.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(start.server) + '"]')
  if (!site) return
  return afterBoardScroll(site, () => {
    const table = site.closest('.table')
    const row = site.offsetParent
    const target = site.querySelector<HTMLElement>('.runTracer [data-current]')
    if (!table || !row || !target) return
    // Offering Rez spreads stacked ice. Use the final slot as the server
    // glides into place, even if the moving marker is briefly clipped.
    const bounds = row.getBoundingClientRect()
    const left = bounds.left + row.clientLeft + site.offsetLeft - row.scrollLeft
    const top = bounds.top + row.clientTop + site.offsetTop - row.scrollTop
    const x = left + site.clientLeft, y = top + site.clientTop + target.offsetTop
    if (!visibleBox(target, new DOMRect(x - 1, y - 1, 2, 2))) return
    const from = origin(table, start)
    const right = left + site.offsetWidth
    const moves: Animation[] = []
    const svg = document.createElementNS(svgNS, 'svg')
    svg.classList.add('runUplink')
    svg.setAttribute('aria-hidden', 'true')
    document.body.append(svg)

    function path(d: string, width: number, bright = false) {
      const el = document.createElementNS(svgNS, 'path')
      el.setAttribute('d', d)
      el.setAttribute('pathLength', '100')
      el.setAttribute('stroke-width', String(width))
      if (bright) el.setAttribute('stroke', '#edfffc')
      svg.append(el)
      return el
    }
    function ring(cx: number, cy: number, delay: number, ms: number) {
      const diamond = path(`M${cx} ${cy - 10}l10 10 -10 10 -10 -10Z`, 1.6)
      diamond.setAttribute('vector-effect', 'non-scaling-stroke')
      moves.push(diamond.animate([
        { scale: .85, opacity: 1 }, { scale: 3, opacity: 0 },
      ], { delay: duration(delay), duration: duration(ms), easing: 'ease-out' }))
    }

    if (from) {
      const sx = midX(from), sy = midY(from)
      const bend = table.classList.contains('corp') ? -8 : 8
      const dy = (y - sy) / 3
      const curve = `M${sx} ${sy} C${sx} ${sy + dy + bend},${x} ${y - dy + bend},${x} ${y}`
      ring(sx, sy, 0, 178)
      // Shared distances along the curve keep the bright tip and its
      // trailing light together on both short and long paths.
      const travel = [
        { offset: 0, head: 0, tail: 0 },
        { offset: .25, head: 56, tail: 13 },
        { offset: .45, head: 88, tail: 42 },
        { offset: .6, head: 100, tail: 64 },
        { offset: .85, head: 100, tail: 100 },
      ]
      for (const [width, length, opacity] of [[9, 1, .19], [3.6, .9, .88], [1.5, .42, 1]]) {
        const line = path(curve, width, width < 2)
        moves.push(line.animate(travel.map(({ offset, head, tail }) => {
          const span = (head - tail) * length
          return { offset, opacity: span ? opacity : 0, strokeDasharray: span + ' 102', strokeDashoffset: span - head }
        }), duration(425)))
      }
      const tip = path('M0 -4L4 0 0 4 -4 0Z', 1, true)
      tip.style.fill = '#edfffc'
      tip.style.offsetPath = `path("${curve}")`
      tip.style.offsetRotate = '0deg'
      moves.push(tip.animate(travel.map(({ offset, head }) => ({
        offset, offsetDistance: head + '%', opacity: offset < .85 ? 1 : 0,
      })), duration(425)))
    }

    const delay = from ? 225 : 0
    const impact = { delay: duration(delay), duration: duration(200), easing: 'ease-out' }
    ring(x, y, delay, 200)
    const sweep = path(`M${x} ${y}H${right}`, 1.7, true)
    sweep.style.strokeDasharray = '100 102'
    moves.push(sweep.animate([{ strokeDashoffset: 100, opacity: 1 }, { strokeDashoffset: 0, opacity: 0 }], impact))
    for (const move of moves) move.id = 'boardMotion'
    return clearOnInteraction(moves.at(-1)!, () => {
      moves.forEach(move => move.cancel())
      svg.remove()
    })
  })
}

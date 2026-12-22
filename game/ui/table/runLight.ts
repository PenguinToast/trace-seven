import { duration } from '../animationSpeed.ts'
import { settledCenter } from './glide.ts'
import { boardSource, svgNS, visibleBox } from './motionElements.ts'
import { trackFlight } from './motionLifecycle.ts'
import { runRoute } from './runRoute.ts'

export function runnerBox(table: Element) {
  const runner = table.querySelector('.pilot.runner :is(.ident, .introSeat)')
  return visibleBox(runner?.querySelector('.avatar')) ?? visibleBox(runner)
}

// Both ends of a run can belong to a specific card, even an identity.
// Use its portrait where it fits, otherwise the exposed button or tab.
export function runCard(table: Element, uid?: string) {
  const card = uid && boardSource(table, uid)
  if (!card) return
  const portrait = card.querySelector('.avatar')
  const face = visibleBox(portrait)
  if (portrait && face) return { element: portrait, box: face }
  const box = visibleBox(card)
  if (box) return { element: card, box }
}

// An offer to rez can move a server. Opening access on a phone can
// move its entire row as well. Both settle before the arrow arrives.
export function serverFrame(site: HTMLElement) {
  const box = site.getBoundingClientRect()
  const { x, y } = settledCenter(site, box)
  return new DOMRect(x - box.width / 2 + site.clientLeft, y - box.height / 2 + site.clientTop,
    site.clientWidth, site.clientHeight)
}

// A redirect or a stop can remove the live marker before the animation.
// Rebuild its position from the same rail stops, accounting for a moving row.
export function runStop(site: HTMLElement, fromTop: boolean, iceAhead: number, reached = false) {
  const roots = site.querySelector('.roots')!
  const { stops, end, count } = runRoute(site.querySelector('.icebank')!, roots, fromTop)
  const frame = serverFrame(site)
  const moving = site.getBoundingClientRect()
  const dx = frame.left - moving.left - site.clientLeft, dy = frame.top - moving.top - site.clientTop
  const settled = (el: Element) => {
    const r = el.getBoundingClientRect()
    return visibleBox(el, new DOMRect(r.x + dx, r.y + dy, r.width, r.height))
  }
  const at = reached ? end : stops[Math.max(0, count - iceAhead)]
  const current = { x: moving.left + site.clientLeft, y: at }
  return { frame, x: frame.left, y: at + dy, current, settled, roots }
}

export function runLight(name: 'runUplink' | 'runOutcome' | 'traceLock' | 'runDetour' | 'runSwitchback' | 'runIntercept' | 'runBridge' | 'objectiveHandoff' | 'hqPulseTrace' | 'hqAccessLink', parent: Element = document.body) {
  const moves: Animation[] = []
  const svg = document.createElementNS(svgNS, 'svg')
  svg.classList.add(name)
  svg.setAttribute('aria-hidden', 'true')
  // A rail is only one pixel wide. In WebKit a filter on that viewport
  // can lose the whole drawing. Group the strokes so the glow follows
  // their actual bounds, including either side of the rail.
  const table = parent.closest('.table')
  if (!table) svg.classList.add('runOverlay')
  const strokes = table ? svg.appendChild(document.createElementNS(svgNS, 'g')) : svg

  function path(d: string, width: number, bright = false) {
    // A stop or redirect still needs to measure its destination. Mount
    // the light only when drawing, after those geometry reads.
    if (!svg.parentNode) parent.append(svg)
    const el = document.createElementNS(svgNS, 'path')
    el.setAttribute('d', d)
    el.setAttribute('pathLength', '100')
    el.setAttribute('stroke-width', String(width))
    if (bright) el.setAttribute('stroke', '#edfffc')
    strokes.append(el)
    return el
  }
  function ring(cx: number, cy: number, delay: number, ms: number, radius = 10) {
    const diamond = path(`M${cx} ${cy - 10}l10 10 -10 10 -10 -10Z`, 1.6)
    diamond.setAttribute('vector-effect', 'non-scaling-stroke')
    moves.push(diamond.animate([
      { scale: radius / 10, opacity: 1 }, { scale: radius / 10 + 2, opacity: 0 },
    ], { delay: duration(delay), duration: duration(ms), easing: 'ease-out' }))
  }

  function streak(curve: string, ms: number, delay = 0, returning = false, marker?: HTMLElement) {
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
      }), { duration: duration(ms), delay: duration(delay) }))
    }
    const tip = marker ?? path(returning ? 'M0 -8L8 0 0 8 -8 0Z' : 'M0 -4L4 0 0 4 -4 0Z', 1, true)
    tip.style.fill = returning ? 'currentColor' : '#edfffc'
    tip.style.offsetPath = `path("${curve}")`
    tip.style.offsetRotate = '0deg'
    moves.push(tip.animate(travel.map(({ offset, head }) => ({
      offset, offsetDistance: head + '%', opacity: offset < .85 ? 1 : 0,
    })), { duration: duration(ms), delay: duration(delay) }))
  }

  function finish(cleanup?: () => void) {
    // A rail-mounted light scrolls with its server as the board follows
    // play. Only viewport overlays go stale when a row or panel scrolls.
    return trackFlight(moves, () => {
      svg.remove()
      cleanup?.()
    }, table ? [table] : [], {
      // These routes carry the marker itself. A press can hurry it
      // along the path while the server and traversal are still valid.
      input: name === 'runDetour' || name === 'runSwitchback' ? 'finish' : undefined,
    })
  }
  return { svg, moves, path, ring, streak, finish }
}

import type { RunOutcome, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, midX, midY, visibleBox } from './motionElements.ts'
import { animateHalo } from './iceRez.ts'
import { runLight, runnerBox, serverFrame } from './runLight.ts'
import { runRoute } from './runRoute.ts'

type Light = ReturnType<typeof runLight>
const colors = { success: '#73f5d7', jack: '#b5c8ff', ice: '#ff896f', stop: '#a8daff' }

// Leave the position marker with the breach. Access can start in this
// same decision, so keep the arrival local to the root and out of the panel.
function arrive(light: Light, x: number, y: number, node: DOMRect) {
  const a = midX(node), b = midY(node)
  light.streak(`M${x} ${y} Q${x + (a - x) / 2} ${b} ${a} ${b}`, 255, 68)
  light.ring(a, b, 195, 310, Math.min(node.width / 2, 35))
}

function withdraw(light: Light, x: number, y: number, edge: number, top: number, who?: DOMRect) {
  let route = `M${x} ${y} V${edge}`
  if (who) {
    const a = midX(who), b = midY(who)
    // On a portrait phone the Runner sits above the servers. Double back
    // through the gutter so the retreat doesn't light up another central.
    const bend = edge > y ? 22 : -22
    if (edge > y && b < top) {
      const gutter = Math.max(5, x - 7)
      route += ` C${x} ${edge + 12}, ${gutter} ${edge + 12}, ${gutter} ${edge} V${top}`
      route += ` C${gutter} ${top - 23}, ${a} ${top - 23}, ${a} ${b}`
    } else route += ` C${x} ${edge + bend}, ${a} ${edge + bend}, ${a} ${b}`
    light.ring(a, b, 295, 220)
  }
  light.streak(route, 514, 0, true)
}

function shatter(light: Light, x: number, y: number, ice?: DOMRect) {
  if (ice) {
    const origin = Math.abs(y - ice.top) < Math.abs(y - ice.bottom) ? ice.top : ice.bottom
    light.streak(`M${ice.right} ${origin} H${ice.left} L${x} ${y}`, 222)
  }
  light.ring(x, y, 120, 300)
  // Four corners of the marker fly apart exactly where the ice struck it.
  for (const [u, v] of [[0, -1], [1, 0], [0, 1], [-1, 0]]) {
    const corner = `M${x + (u - v) * 5} ${y + (u + v) * 5} L${x + u * 10} ${y + v * 10} L${x + (u + v) * 5} ${y + (v - u) * 5}`
    const piece = light.path(corner, 2.5)
    light.moves.push(piece.animate([
      { opacity: 1, stroke: colors.success },
      { opacity: 1, stroke: '#edfffc', translate: '0', offset: .26, easing: 'ease-out' },
      { opacity: .88, stroke: colors.ice, offset: .53 },
      { opacity: 0, translate: `${u * 27}px ${v * 27}px`, scale: .55 },
    ], duration(465)))
  }
}

function illustrate(light: Light, table: Element, result: RunOutcome, viewer: Side) {
  const site = table.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(result.server) + '"]')
  if (!site?.offsetParent || result.kind === 'stop') return
  const fromTop = viewer === 'corp'
  const roots = site.querySelector('.roots')!
  const { stops, end, count } = runRoute(site.querySelector('.icebank')!, roots, fromTop)
  const frame = serverFrame(site)
  const moving = site.getBoundingClientRect()
  const dx = frame.left - moving.left - site.clientLeft, dy = frame.top - moving.top - site.clientTop
  const settled = (el: Element) => {
    const r = el.getBoundingClientRect()
    return visibleBox(el, new DOMRect(r.x + dx, r.y + dy, r.width, r.height))
  }
  // On jack-out or a stop the live marker may already be gone. Use the
  // recorded position and the very same slot edges the live rail measures.
  const x = frame.left
  const y = dy + (result.kind === 'success' ? end : stops[Math.max(0, count - result.iceAhead)])
  if (!visibleBox(site, new DOMRect(x - 1, y - 1, 2, 2))) return
  if (result.kind === 'success') {
    const node = settled(roots.querySelector('.node span') ?? roots)
    if (node) arrive(light, x, y, node)
    else light.ring(x, y, 0, 365)
  } else if (result.kind === 'jack') {
    const row = site.closest('.serverrow')!.getBoundingClientRect()
    const arena = site.closest('.arena')!.getBoundingClientRect()
    const edge = fromTop ? Math.max(row.top, arena.top, frame.top + 4)
      : Math.min(row.bottom, arena.bottom, frame.bottom - 4)
    withdraw(light, x, y, edge, Math.max(row.top, arena.top), runnerBox(table))
  } else {
    const ice = result.sourceUid && table.querySelector('.icebank [data-uid="' + CSS.escape(result.sourceUid) + '"]')
    const slot = ice && ice.closest('.icebank > div')
    const box = slot ? (site.contains(slot) ? settled(slot) : visibleBox(slot)) : undefined
    if (ice && box) animateHalo(ice, colors.ice, 0, light.moves)
    shatter(light, x, y, box)
  }
}

export function animateRunOutcome(result: RunOutcome, caption: string, viewer: Side) {
  const divider = document.querySelector<HTMLElement>('.table .divider')
  if (!divider) return
  return afterBoardScroll(divider, () => {
    const light = runLight('runOutcome')
    light.svg.dataset.outcome = result.kind
    light.svg.style.color = colors[result.kind]
    illustrate(light, divider.closest('.table')!, result, viewer)
    const label = document.createElement('small')
    label.className = 'outcomeCaption'
    label.textContent = caption
    label.style.color = colors[result.kind]
    label.setAttribute('aria-hidden', 'true') // Last change announces the result.
    divider.append(label)
    light.moves.push(label.animate([
      { opacity: 1 }, { opacity: 1, offset: .85 }, { opacity: 0 },
    ], duration(660)))
    return light.finish(() => label.remove())
  })
}

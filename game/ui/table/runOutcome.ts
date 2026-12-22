import { type Message } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { RunOutcome, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { afterBoardScroll } from './motionLifecycle.ts'
import { animateHalo } from './iceRez.ts'
import { runCard, runLight, runnerBox, runStop } from './runLight.ts'
import { stopTrail, type Strike } from './runTrail.ts'

type Light = ReturnType<typeof runLight>
const colors = { success: '#73f5d7', jack: '#b5c8ff', ice: '#ff896f', stop: '#a8daff' }

// Leave the position marker with the breach. Access can start in this
// same decision, so keep the arrival local to the root and out of the panel.
function arrive(light: Light, x: number, y: number, node: DOMRect | undefined, delay: number) {
  const cx = node ? midX(node) : x, cy = node ? midY(node) : y
  const radius = node ? Math.min(node.width / 2, 35) : 10, pad = radius + 22
  const left = Math.floor(Math.min(x - 6, cx - pad)), top = Math.floor(Math.min(y - 6, cy - pad))
  const a = cx - left, b = cy - top
  const layer = document.createElement('div')
  layer.className = 'runOverlay runOutcome'
  layer.dataset.outcome = 'success'
  layer.setAttribute('aria-hidden', 'true')
  Object.assign(layer.style, { left: left + 'px', top: top + 'px', color: colors.success,
    width: Math.ceil(Math.max(x + 6, cx + pad) - left) + 'px',
    height: Math.ceil(Math.max(y + 6, cy + pad) - top) + 'px' })
  document.body.append(layer)
  const at = delay || 68
  if (node) {
    const tip = document.createElement('i')
    light.svg.classList.remove('runOutcome')
    layer.append(light.svg, tip)
    const start = x - left
    light.streak(`M${start} ${y - top} Q${(start + a) / 2} ${b} ${a} ${b}`, 255, at, false, tip)
  }
  // Moving SVG paths force layout on each frame. Keep only the painted
  // dashes in the small SVG. Stretch each side of the ring lengthwise
  // so it expands around the same center without thickening the stroke.
  const timing = { delay: duration(node ? at + 127 : delay), duration: duration(node ? 310 : 365), easing: 'ease-out' }
  for (const u of [-1, 1]) for (const v of [-1, 1]) {
    const edge = document.createElement('b')
    layer.append(edge)
    const place = (r: number) => `translate(${a + u * r / 2}px,${b + v * r / 2}px) rotate(${-45 * u * v}deg) scaleX(${(r * Math.SQRT2 + 1) / 80})`
    light.moves.push(edge.animate([
      { transform: place(radius), opacity: 1 }, { transform: place(radius + 20), opacity: 0 },
    ], timing))
  }
  return layer
}

function withdraw(light: Light, x: number, y: number, edge: number, top: number, delay: number, who?: DOMRect) {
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
    light.ring(a, b, delay + 295, 220)
  }
  light.streak(route, 514, delay, true)
}

function shatter(light: Light, kind: 'ice' | 'stop', x: number, y: number, delay: number, source?: Strike) {
  const strike = stopTrail(kind, x, y, delay, source)
  if (strike) {
    light.moves.push(strike.clock)
    return strike.canvas
  }
  if (source) {
    const { x: sx, y: sy, near } = source
    const bend = near === undefined ? `Q${sx} ${y}` : `H${near} L`
    light.streak(`M${sx} ${sy} ${bend} ${x} ${y}`, 222, delay)
  }
  light.ring(x, y, delay + 120, 300)
  // Keep the marker at the actual stopping point, even if the card
  // that stopped the run is elsewhere on the board or out of view.
  for (const [u, v] of [[0, -1], [1, 0], [0, 1], [-1, 0]]) {
    const corner = `M${x + (u - v) * 5} ${y + (u + v) * 5} L${x + u * 10} ${y + v * 10} L${x + (u + v) * 5} ${y + (v - u) * 5}`
    const piece = light.path(corner, 2.5)
    light.moves.push(piece.animate([
      { opacity: 1, stroke: colors.success },
      { opacity: 1, stroke: '#edfffc', translate: '0', offset: .26, easing: 'ease-out' },
      { opacity: .88, stroke: light.svg.style.color, offset: .53 },
      { opacity: 0, translate: `${u * 27}px ${v * 27}px`, scale: .55 },
    ], { duration: duration(465), delay: duration(delay) }))
  }
}

function illustrate(light: Light, table: Element, result: RunOutcome, viewer: Side, delay: number) {
  const site = table.querySelector<HTMLElement>('.site[data-site="' + CSS.escape(result.server) + '"]')
  if (!site?.offsetParent) return
  const fromTop = viewer === 'corp'
  const { frame, x, y, settled, roots } = runStop(site, fromTop, result.iceAhead, result.kind === 'success')
  if (!visibleBox(site, new DOMRect(x - 1, y - 1, 2, 2))) return
  if (result.kind === 'success') {
    const node = settled(roots.querySelector('.node span') ?? roots)
    return arrive(light, x, y, node, delay)
  } else if (result.kind === 'jack') {
    const row = site.closest('.serverrow')!.getBoundingClientRect()
    const arena = site.closest('.arena')!.getBoundingClientRect()
    const edge = fromTop ? Math.max(row.top, arena.top, frame.top + 4)
      : Math.min(row.bottom, arena.bottom, frame.bottom - 4)
    withdraw(light, x, y, edge, Math.max(row.top, arena.top), delay, runnerBox(table))
  } else if (result.kind === 'ice') {
    const ice = result.sourceUid && table.querySelector('.icebank [data-uid="' + CSS.escape(result.sourceUid) + '"]')
    const slot = ice && ice.closest('.icebank > div')
    const box = slot ? (site.contains(slot) ? settled(slot) : visibleBox(slot)) : undefined
    if (ice && box) {
      animateHalo(ice, colors.ice, delay, light.moves)
      const edge = Math.abs(y - box.top) < Math.abs(y - box.bottom) ? box.top : box.bottom
      // A forced encounter can strike from either side of the attacked
      // server. Sweep toward the marker without doubling back over the ice.
      const [far, near] = x > midX(box) ? [box.left, box.right] : [box.right, box.left]
      return shatter(light, 'ice', x, y, delay, { x: far, y: edge, near })
    }
    return shatter(light, 'ice', x, y, delay)
  } else {
    const source = runCard(table, result.sourceUid)
    if (source && !source.element.closest('.ident')) animateHalo(source.element, colors.stop, delay, light.moves)
    return shatter(light, 'stop', x, y, delay, source && { x: midX(source.box), y: midY(source.box) })
  }
}

export function animateRunOutcome(result: RunOutcome, caption: Message | undefined, viewer: Side, delay = 0) {
  const divider = document.querySelector<HTMLElement>('.table .divider')
  if (!divider) return
  return afterBoardScroll(divider, () => {
    const light = runLight('runOutcome')
    light.svg.dataset.outcome = result.kind
    light.svg.style.color = colors[result.kind]
    const layer = illustrate(light, divider.closest('.table')!, result, viewer, delay)
    // An active replacement already labels the success. Keep its source
    // visible and inspectable as the light travels from the server.
    if (!caption) {
      if (light.moves.length) return light.finish(() => layer?.remove())
      light.svg.remove()
      return
    }
    const label = document.createElement('small')
    label.className = 'outcomeCaption'
    label.textContent = motionText(caption)
    label.style.color = colors[result.kind]
    label.setAttribute('aria-hidden', 'true') // Last change announces the result.
    divider.append(label)
    light.moves.push(label.animate([
      { opacity: 1 }, { opacity: 1, offset: .85 }, { opacity: 0 },
    ], duration(660 + delay)))
    return light.finish(() => {
      layer?.remove()
      label.remove()
    })
  })
}

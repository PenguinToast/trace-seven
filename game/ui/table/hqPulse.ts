import { cardFlight, handLanding, type CardFlight } from './cardFlight.ts'
import { settledCenter } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { duration } from '../animationSpeed.ts'
import { clearFlight } from './motionLifecycle.ts'
import { runLight } from './runLight.ts'
import { hqTurn } from './hqFlip.ts'

export const hqLift = hqTurn + 135
const hqTravel = 340
// runLight's tip reaches the artwork 60% through the streak. Let the
// card settle during the scan, so attention follows the light to the panel.
export const hqArrival = hqLift + hqTravel * .6
export const accessSweep = 216
const ms = hqArrival + accessSweep
const turned = hqTurn / ms
const arrived = hqArrival / ms

function traceHQ(flight: CardFlight, hq: Element, box: DOMRect, lane: number, x: number, y: number, delay: number) {
  const { x: a, y: b } = settledCenter(hq, box)
  const bend = Math.min(20, Math.max(0, b - lane) / 3, Math.abs(x - a) * .45)
  const dx = Math.sign(x - a) * bend
  const route = `M${a} ${b} V${lane + bend} L${a + dx} ${lane} H${x - dx * .55} L${x} ${lane - bend * .55} V${y}`
  const light = runLight('hqPulseTrace', flight.layer)
  flight.fx(light.path(route, 2), [
    { strokeDasharray: '0 102', opacity: 0 }, { opacity: .9, offset: .09 },
    { strokeDasharray: '100 102', offset: .29 },
    { opacity: .9, offset: .8 }, { strokeDasharray: '100 102', opacity: 0 },
  ], ms)
  light.ring(a, b, delay, 370, box.width / 2)
  light.streak(route, 440, delay + 42)
  flight.moves.push(...light.moves)
}

// Only a rendered, revealed HQ slot can be a target. Never infer a
// position from the title, a public notice, or the remaining card backs.
export function pulseHQ(table: Element, uid: string, delay: number) {
  const fan = table.querySelector('.opponentHand[data-side=corp]')
  const card = fan?.querySelector<HTMLElement>('[data-opponent-uid="' + CSS.escape(uid) + '"]')
  if (!fan || !card) return
  const landing = handLanding(card)
  if (!landing) return
  const { x, y, slot: { width, angle } } = landing
  const surface = card.querySelector<HTMLElement>('.hqFace') ?? card
  const height = surface.offsetHeight
  const strip = card.offsetHeight
  const flight = cardFlight('hqPulse', { wait: delay })
  const { layer, fx, moves } = flight
  const hq = table.querySelector('[data-central=hq] .node > span')
  const box = visibleBox(hq)
  if (hq && box) traceHQ(flight, hq, box, fan.getBoundingClientRect().bottom + 3, x, y + strip * .28, delay)

  // The original button keeps its hit target and preview throughout.
  const face = document.createElement('div')
  face.className = 'hqPulseCard'
  face.dataset.accessUid = uid
  Object.assign(face.style, {
    left: x - width / 2 + 'px', top: y - strip / 2 + 'px', transformOrigin: 'center ' + strip / 2 + 'px',
    width: width + 'px', height: height + 'px', rotate: angle + 'deg',
  })
  for (const child of surface.children) face.append(child.cloneNode(true))
  layer.append(face)
  // Leave a turning card in place until the pulse starts to lift it.
  if (fan.querySelector('.hqFlip')) {
    fx(card, [{ opacity: 1 }, { opacity: 1, offset: turned }, { opacity: 0, offset: turned }, { opacity: 0 }], ms)
    fx(face, [{ opacity: 0 }, { opacity: 0, offset: turned }, { opacity: 1, offset: turned }, { opacity: 1 }], ms)
  } else fx(card, [{ opacity: 0 }, { opacity: 0 }], ms)
  const rest = { translate: '0 0', scale: 1, boxShadow: '0 4px 10px #02081299' }
  const edge = height > strip
  const raised = { translate: edge ? '0 6%' : '0 14%', scale: edge ? 1 : 1.095,
    boxShadow: '0 5px 11px #010610a8, 0 0 0 3px #73f5d7, 0 0 20px #73f5d7b3' }
  if (edge) {
    // Uncover the rest of the same printing while it is highlighted.
    // Keep the agenda badge attached to the moving edge.
    const cropped = { clipPath: `inset(-24px -24px ${height - strip}px)` }
    const full = { clipPath: 'inset(-24px)' }
    const reveal = (el: Element, a: Keyframe, b: Keyframe) => fx(el, [
      a, { ...a, offset: turned }, { ...b, offset: hqLift / ms }, { ...b, offset: arrived }, a,
    ], ms)
    reveal(face, cropped, full)
    const badge = face.querySelector('.openHandValue')
    if (badge) reveal(badge, { bottom: height - strip + 2 + 'px' }, { bottom: '-3px' })
  }
  fx(face, [rest, { ...rest, offset: turned, easing: 'ease-out' }, { ...raised, offset: hqLift / ms },
    { ...raised, offset: arrived, easing: 'ease-in-out' }, rest], ms)
  // The next access can interrupt the pulse. Keep every sleeve in place.
  for (const neighbor of fan.querySelectorAll(':scope > button')) {
    if (neighbor === card) continue
    const dim = { filter: 'brightness(.78)' }, normal = { filter: 'brightness(1)' }
    fx(neighbor, [normal, { ...dim, offset: turned }, { ...dim, offset: arrived }, normal], ms)
  }
  document.body.append(layer)
  return { face, clear: clearFlight(layer, moves, card, ...(hq ? [hq] : [])) }
}

// The desk slides into place while the card turns. Measure both ends at
// the top of the lift and follow the gutter, clear of the action buttons.
export function linkHQ(face: HTMLElement, decision: Element) {
  if (!face.isConnected || !decision.isConnected) return
  const source = visibleBox(face), target = visibleBox(decision)
  if (!source || !target) return
  const edge = decision.closest('.table')?.querySelector('.opponentHand[data-hq-access]')
  const x = midX(source), y = Math.min(source.bottom, edge?.getBoundingClientRect().bottom ?? Infinity) - 7
  const end = midY(target), gutter = Math.max(4, target.left - 23)
  const dx = Math.sign(gutter - x), dy = Math.sign(end - y)
  const bend = Math.min(12, Math.abs(gutter - x) / 2, Math.abs(end - y) / 2, target.left - gutter)
  const route = `M${x} ${y} H${gutter - dx * bend} L${gutter} ${y + dy * bend} V${end - dy * bend} L${gutter + bend} ${end} H${target.left}`
  const light = runLight('hqAccessLink', face.parentElement!)
  light.moves.push(light.path(route, 1.5).animate([
    { strokeDasharray: '0 102', opacity: 0 }, { opacity: .74, offset: .15 },
    { strokeDasharray: '100 102', opacity: .65, offset: .6 }, { opacity: 0 },
  ], duration(hqTravel)))
  light.streak(route, hqTravel)
  return clearFlight(light.svg, light.moves, decision)
}

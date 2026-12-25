import { cardFlight, handLanding, type CardFlight } from './cardFlight.ts'
import { settledCenter } from './glide.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { duration } from '../animationSpeed.ts'
import { clearFlight, trackFlight } from './motionLifecycle.ts'
import { returnHQ, trackHQ } from './hqReturn.ts'
import { runLight } from './runLight.ts'
import { hqTurn } from './hqTurn.ts'

// runLight's tip reaches the artwork 60% through the streak. Let the
// card settle during the scan, so attention follows the light to the panel.
export const pullEdge = 108
export const accessSweep = 216
function scanTiming(lift: number, travel: number) {
  return { lift, travel, arrival: lift + travel * .6 }
}
const pull = scanTiming(pullEdge, 200)
const inPlace = scanTiming(hqTurn + 135, 340)
const incoming = scanTiming(42, 440)
const ms = inPlace.arrival + accessSweep
const turned = hqTurn / ms
const arrived = inPlace.arrival / ms

// Route the signal above the servers even when the artwork extends behind them.
function fanEdge(fan: Element) {
  const box = fan.getBoundingClientRect()
  const clearance = parseFloat(getComputedStyle(fan).getPropertyValue('--hq-clearance'))
  return box.top + Math.min(box.height, clearance || box.height)
}

function traceHQ(flight: CardFlight, hq: Element, box: DOMRect, lane: number, x: number, y: number, delay: number, pace = 1) {
  const { x: a, y: b } = settledCenter(hq, box)
  const bend = Math.min(20, Math.max(0, b - lane) / 3, Math.abs(x - a) * .45)
  const dx = Math.sign(x - a) * bend
  const route = `M${a} ${b} V${lane + bend} L${a + dx} ${lane} H${x - dx * .55} L${x} ${lane - bend * .55} V${y}`
  const light = runLight('hqPulseTrace', flight.layer)
  flight.fx(light.path(route, 2), [
    { strokeDasharray: '0 102', opacity: 0 }, { opacity: .9, offset: .09 },
    { strokeDasharray: '100 102', offset: .29 },
    { opacity: .9, offset: .8 }, { strokeDasharray: '100 102', opacity: 0 },
  ], ms * pace)
  light.ring(a, b, delay, 370 * pace, box.width / 2)
  light.streak(route, incoming.travel * pace, delay + incoming.lift * pace)
  flight.moves.push(...light.moves)
}

// Only a rendered, revealed HQ slot can be a target. Never infer a
// position from the title, a public notice, or the remaining card backs.
export function pulseHQ(table: Element, uid: string, delay: number, pullPace?: number) {
  const fan = table.querySelector('.opponentHand[data-side=corp]')
  const card = fan?.querySelector<HTMLElement>('[data-opponent-uid="' + CSS.escape(uid) + '"]')
  if (!fan || !card) return
  const landing = handLanding(card)
  if (!landing) return
  const { x, y, slot: { angle } } = landing
  const surface = card.querySelector<HTMLElement>('.hqFace')
  const style = getComputedStyle(surface ?? card)
  const width = parseFloat(style.width), height = parseFloat(style.height)
  // A run can pan the title off the top while leaving the center of a
  // full sleeve visible. Keep the flip in the mat and scan from HQ then.
  if (surface && !table.hasAttribute('data-hand-grid') && y - height / 2 < fan.parentElement!.getBoundingClientRect().top) return
  const flight = cardFlight('hqPulse', { wait: delay })
  const { layer, fx } = flight
  const hq = table.querySelector('[data-central=hq] .node > span')
  const box = visibleBox(hq)
  if (hq && box) {
    const edge = fanEdge(fan)
    // Have the incoming tip reach the selected sleeve as it turns.
    const pace = pullPace === undefined ? 1 : pullPace * pullEdge / incoming.arrival
    traceHQ(flight, hq, box, edge + 3, x, Math.min(y + height * .28, edge - 8), delay, pace)
  }

  // The pull owns both printings. Route the scan from the marked slot
  // without creating another raised face or repainting the whole fan.
  if (pullPace !== undefined) {
    document.body.append(layer)
    const finish = trackFlight(flight.moves, () => layer.remove(), hq ? [card, hq] : [card])
    return { face: card, timing: pull, finish }
  }

  // The original button keeps its hit target and preview throughout.
  const face = document.createElement('div')
  face.className = 'hqPulseCard'
  face.dataset.accessUid = uid
  Object.assign(face.style, {
    left: x - width / 2 + 'px', top: y - height / 2 + 'px',
    width: width + 'px', height: height + 'px', rotate: angle + 'deg', borderRadius: style.borderRadius,
  })
  for (const child of (surface ?? card).children) face.append(child.cloneNode(true))
  layer.append(face)
  function lift(el: Element, from: Keyframe, to: Keyframe) {
    fx(el, [from, { ...from, offset: turned, easing: 'ease-out' }, { ...to, offset: inPlace.lift / ms },
      { ...to, offset: arrived, easing: 'ease-in-out' }, from], ms)
  }
  const glow = '0 5px 11px #010610a8, 0 0 0 3px #73f5d7, 0 0 20px #73f5d7b3'
  if (surface) {
    // Move the opaque art behind the servers and its foreground image
    // along the same tilted axis. Blending the foreground changes only
    // the overlap, so the exposed face never fades or jumps at cleanup.
    const rest = { transform: 'translateY(0)' }, raised = { transform: 'translateY(6%)' }
    lift(surface, rest, raised)
    lift(face, { ...rest, opacity: 0, boxShadow: 'none' }, { ...raised, opacity: 1, boxShadow: glow })
    const points = surface.querySelector('.openHandValue')
    if (points) {
      const { left, bottom } = getComputedStyle(points)
      for (const badge of [points, face.querySelector('.openHandValue')!])
        lift(badge, { left, bottom }, { left: '50%', bottom: '-3px' })
    }
  } else {
    fx(card, [{ opacity: 0 }, { opacity: 0 }], ms)
    lift(face, { translate: '0 0', scale: 1, boxShadow: '0 4px 10px #02081299' },
      { translate: '0 14%', scale: 1.095, boxShadow: glow })
  }
  // The next access can interrupt the pulse. Keep every sleeve in place.
  for (const neighbor of fan.querySelectorAll(':scope > button')) {
    if (neighbor === card) continue
    const dim = { filter: 'brightness(.78)' }, normal = { filter: 'brightness(1)' }
    fx(neighbor, [normal, { ...dim, offset: turned }, { ...dim, offset: arrived }, normal], ms)
  }
  document.body.append(layer)
  // Pressing a decision precedes confirmation. Let the face keep moving
  // through the press (including keyboard navigation and replay steps).
  const clear = trackHQ(card, face, flight, hq ? [card, hq] : [card])
  return { face, timing: inPlace, finish() {
    // A steal or trash took the slot, or the closing flip already
    // picked up the foreground. Only an unchanged face returns here.
    if (layer.isConnected && card.isConnected) returnHQ(card, surface ?? card)
    else clear()
  } }
}

// The desk slides into place while the card turns. Measure both ends at
// the top of the lift and follow the gutter, clear of the action buttons.
export function linkHQ(face: HTMLElement, decision: Element, travel: number) {
  if (!face.isConnected || !decision.isConnected) return
  const source = visibleBox(face), target = visibleBox(decision)
  if (!source || !target) return
  const edge = decision.closest('.table')?.querySelector('.opponentHand[data-hq-access]')
  const x = midX(source), y = Math.min(source.bottom, edge ? fanEdge(edge) : Infinity) - 7
  const end = midY(target), gutter = Math.max(4, target.left - 23)
  const dx = Math.sign(gutter - x), dy = Math.sign(end - y)
  const bend = Math.min(12, Math.abs(gutter - x) / 2, Math.abs(end - y) / 2, target.left - gutter)
  const route = `M${x} ${y} H${gutter - dx * bend} L${gutter} ${y + dy * bend} V${end - dy * bend} L${gutter + bend} ${end} H${target.left}`
  const light = runLight('hqAccessLink', face.closest('.hqPulse') ?? document.body)
  light.moves.push(light.path(route, 1.5).animate([
    { strokeDasharray: '0 102', opacity: 0 }, { opacity: .74, offset: .15 },
    { strokeDasharray: '100 102', opacity: .65, offset: .6 }, { opacity: 0 },
  ], duration(travel)))
  light.streak(route, travel)
  return clearFlight(light.svg, light.moves, face, decision)
}

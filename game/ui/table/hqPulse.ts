import { cardFlight, handLanding, type CardFlight } from './cardFlight.ts'
import { settledCenter } from './glide.ts'
import { visibleBox } from './motionElements.ts'
import { clearFlight } from './motionLifecycle.ts'
import { runLight } from './runLight.ts'

const ms = 1080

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
  const height = card.offsetHeight
  const flight = cardFlight('hqPulse', { wait: delay })
  const { layer, fx, moves } = flight
  const hq = table.querySelector('[data-central=hq] .node > span')
  const box = visibleBox(hq)
  if (hq && box) traceHQ(flight, hq, box, fan.getBoundingClientRect().bottom + 3, x, y + height * .28, delay)

  // The original button keeps its hit target and preview throughout.
  const face = document.createElement('div')
  face.className = 'hqPulseCard'
  face.dataset.accessUid = uid
  Object.assign(face.style, {
    left: x - width / 2 + 'px', top: y - height / 2 + 'px',
    width: width + 'px', height: height + 'px', rotate: angle + 'deg',
  })
  for (const child of card.children) face.append(child.cloneNode(true))
  layer.append(face)
  // Leave a turning card in place until the pulse starts to lift it.
  if (fan.querySelector('.hqFlip')) {
    fx(card, [{ opacity: 1 }, { opacity: 1, offset: .2 }, { opacity: 0, offset: .2 }, { opacity: 0 }], ms)
    fx(face, [{ opacity: 0 }, { opacity: 0, offset: .2 }, { opacity: 1, offset: .2 }, { opacity: 1 }], ms)
  } else fx(card, [{ opacity: 0 }, { opacity: 0 }], ms)
  const rest = { translate: '0 0', scale: 1, boxShadow: '0 4px 10px #02081299' }
  const raised = { translate: '0 22.5%', scale: 1.095, boxShadow: '0 5px 11px #010610a8, 0 0 0 3px #73f5d7, 0 0 20px #73f5d7b3' }
  fx(face, [rest, { ...rest, offset: .2, easing: 'ease-out' }, { ...raised, offset: .325 },
    { ...raised, offset: .79, easing: 'ease-in-out' }, rest], ms)
  const slots = [...fan.querySelectorAll(':scope > button')]
  const index = slots.indexOf(card)
  for (const [i, neighbor] of slots.entries()) {
    if (i === index) continue
    const aside = { translate: Math.min(13, width * .105) / (i - index) + 'px', filter: 'brightness(.78)' }
    const normal = { translate: '0px', filter: 'brightness(1)' }
    fx(neighbor, [normal, { ...aside, offset: .22 }, { ...aside, offset: .81 }, normal], ms)
  }
  document.body.append(layer)
  return clearFlight(layer, moves, card, ...(hq ? [hq] : []))
}

import { cards } from '../../catalog.ts'
import type { InstallEvent } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import './installMotion.css'

type Style = 'slide' | 'build' | 'place'

// Only the installing seat receives a previous hand handle. Otherwise
// use a public pile, never a guessed position inside either hand.
function origin(table: Element, event: InstallEvent, hand?: DOMRect) {
  const mat = table.querySelector('.arena')!.getBoundingClientRect()
  if (hand?.width && midX(hand) >= mat.left && midX(hand) <= mat.right &&
      midY(hand) >= mat.top && midY(hand) < Math.min(mat.bottom, innerHeight)) return hand
  const seat = table.querySelector('.pilot.' + event.side)
  const pile = (central: string, selector: string) => {
    const site = event.side === 'corp' ? table.querySelector('[data-central="' + central + '"]') : null
    return visibleBox(site?.querySelector('.node svg')) ?? visibleBox(site?.querySelector('.sitename')) ??
      visibleBox(seat?.querySelector(selector))
  }
  if (event.zone === 'hand') return pile('hq', '.seatHand') ?? visibleBox(seat?.querySelector('[title="Hand"]'))
  if (event.zone === 'deck') return pile('rd', '.zones > :nth-child(2)')
  if (event.zone === 'discard') return pile('archives', '[data-discard]')
}

export function animateInstall(card: HTMLElement, event: InstallEvent, hand?: DOMRect) {
  const style: Style = card.closest('.icebank') ? 'slide'
    : event.id && cards[event.id].type === 'program' ? 'build' : 'place'
  if (style === 'place' && !hand) return
  const art = card.querySelector<HTMLElement>(':scope > :is(.cardart, .cardback)')
  if (!art) return
  // The install replaces the ordinary new-card flip. The button and
  // its actions remain live even while the illustration is in transit.
  for (const a of art.getAnimations()) a.cancel()
  return afterBoardScroll(card, () => {
    const end = visibleBox(card)
    if (!end || art.parentElement !== card) return
    const table = card.closest('.table')!
    const start = origin(table, event, hand)
    return land(card, art, style, end, start, !!hand && hand === start)
  })
}

function land(card: HTMLElement, art: HTMLElement, style: Style, end: DOMRect, start?: DOMRect, fromHand = false) {
  const ice = style === 'slide'
  const width = ice ? end.height : end.width
  const tx = midX(end), ty = midY(end)
  const x = start ? midX(start) : tx, y = start ? midY(start) : ty
  const size = start && fromHand ? Math.min(2.2, start.width / width) : .45
  const bend = style === 'place' ? 0 : -Math.min(60, Math.abs(tx - x) * .24)
  const moves: Animation[] = []
  const layer = document.createElement('div')
  layer.className = 'installFlight ' + (ice ? 'installSlide corp' : 'runner')
  layer.setAttribute('aria-hidden', 'true')
  card.closest('.table')!.append(layer)

  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0, easing = 'ease-out') {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), easing, fill: 'backwards' }))
  }
  function tile() {
    // Clone exactly what is on this viewer's mat, including the Corp
    // back. Never look up the art of an unrevealed installation.
    const src = art.cloneNode(true) as HTMLElement
    src.style.width = width + 'px'
    src.style.height = (ice ? end.width : end.height) + 'px'
    layer.append(src)
    return src
  }
  const pose = (x: number, y: number, z: number, roll: number, tilt = 0) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) perspective(660px) rotate(${roll}deg) rotateY(${tilt}deg) scale(${z})`
  if (start && style !== 'place') {
    const svg = document.createElementNS(svgNS, 'svg')
    layer.append(svg)
    trace(svg, moves, `M${x} ${y} Q${(x + tx) / 2} ${(y + ty) / 2 + 2 * bend} ${tx} ${ty}`,
      22, ice ? 368 : 200)
  }
  let wire: HTMLElement | undefined
  let landing: number
  if (style === 'build') {
    if (fromHand) fx(tile(), [
      { opacity: 1, transform: pose(x, y, size, -4) },
      { opacity: .9, filter: 'brightness(1.4)', offset: .5 },
      { opacity: 0, transform: pose(x, y - 16, size * .54, 0) },
    ], 121)
    // Local light bars follow the artwork, even while the card is hovered.
    wire = document.createElement('span')
    wire.className = 'installBuild'
    wire.setAttribute('aria-hidden', 'true')
    card.append(wire)
    const delay = start ? 180 : 76
    landing = delay + 258
    fx(wire, [{ opacity: 0, scale: .4 }, { opacity: 1, scale: 1, offset: delay / landing },
      { opacity: 1, offset: .85 }, { opacity: 0 }], landing)
    fx(art, [{ clipPath: 'inset(50% 0)' }, { clipPath: 'inset(0% 0)' }], 258, delay, 'ease-in-out')
    for (const direction of [-1, 1]) {
      const bar = document.createElement('i')
      wire.append(bar)
      fx(bar, [{ opacity: 0 }, { opacity: 1, offset: .1 }, { opacity: 1, offset: .9 },
        { opacity: 0, translate: '0 ' + direction * 50 + '%' }], 258, delay, 'ease-in-out')
    }
  } else {
    landing = start ? 393 : 238
    const frames = Array.from({ length: 21 }, (_, i) => {
      const t = i / 20, u = t * t * (3 - 2 * t), bow = 4 * u * (1 - u)
      return {
        offset: t, opacity: Math.min(1, (1 - t) * 15),
        transform: pose(x + (tx - x) * u, y + (ty - y) * u + bend * bow,
          size + (1 - size) * u + (ice ? .13 * bow : 0),
          -4 * (1 - u) + (ice ? 90 * u + 7 * bow : 0), ice ? 13 * bow : 0),
      }
    })
    fx(tile(), frames, landing, 0, 'linear')
    fx(art, [{ opacity: 0 }, { opacity: 1, scale: .986, offset: .36 }, {}], 105, landing - 34)
  }
  // Keep captions clear of the scan. Hover, focus or a click can bring
  // up the action immediately, before the animation reaches the edge.
  for (const el of card.querySelectorAll('.cardChip, .tokens, .counterCircuit'))
    fx(el, [{ opacity: 0 }, { opacity: 1 }], 96, landing - 95)
  const color = ice ? '#ffb879' : '#73f5d7'
  if (style !== 'place') fx(card, [{}, {
    boxShadow: `0 0 0 2px ${color}, 0 0 19px ${color}99`, offset: .24,
  }, {}], 230, landing - 36)
  for (const a of moves) a.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    layer.remove()
    wire?.remove()
    for (const move of moves) move.cancel()
  }, card)
}

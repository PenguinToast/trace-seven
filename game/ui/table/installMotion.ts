import { cards } from '../../catalog.ts'
import type { InstallEvent } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { afterBoardScroll, boardFlash, clearOnInteraction, flightTile, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import './installMotion.css'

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
  if (event.zone === 'hand') return pile('hq', '.seatHand') ?? visibleBox(seat?.querySelector('[data-pile=hand]'))
  if (event.zone === 'deck') return pile('rd', '[data-pile=deck]')
  if (event.zone === 'discard') return pile('archives', '[data-discard]')
}

export function animateInstall(card: HTMLElement, event: InstallEvent, hand?: DOMRect) {
  const art = card.querySelector<HTMLElement>(':scope > :is(.cardart, .cardback)')
  if (!art) return
  // The install replaces the ordinary new-card flip. The button and
  // its actions remain live even while the illustration is in transit.
  for (const a of art.getAnimations()) a.cancel()
  return afterBoardScroll(card, () => {
    const end = visibleBox(flightTile(card))
    if (!end || art.parentElement !== card) return
    const table = card.closest('.table')!
    const start = origin(table, event, hand)
    return land(card, art, event, end, start, !!hand && hand === start)
  })
}

function land(card: HTMLElement, art: HTMLElement, event: InstallEvent, end: DOMRect, start?: DOMRect, fromHand = false) {
  // All Corp roots behave alike. Orientation follows the public board
  // slot, never a hidden card's identity or type.
  const ice = event.side === 'corp' && !!card.closest('.icebank')
  const build = event.side === 'runner' && event.id && cards[event.id].type === 'program'
  const width = ice ? end.height : end.width
  const tx = midX(end), ty = midY(end)
  const x = start ? midX(start) : tx, y = start ? midY(start) : ty
  const size = start && fromHand ? Math.min(2.2, start.width / width) : .45
  const bend = -Math.min(60, Math.abs(tx - x) * .24)
  const moves: Animation[] = []
  const layer = document.createElement('div')
  layer.className = 'installFlight ' + (build ? '' : 'installSlide ') + event.side
  layer.setAttribute('aria-hidden', 'true')
  card.closest('.table')!.append(layer)

  function fx(el: Element, frames: Keyframe[], ms: number, delay = 0, easing = 'ease-out') {
    moves.push(el.animate(frames, { duration: duration(ms), delay: duration(delay), easing, fill: 'backwards' }))
  }
  function tile() {
    // Clone exactly what is on this viewer's mat, including the Corp
    // back. Never look up the art of an unrevealed installation.
    const src = art.cloneNode(true) as HTMLElement
    if (ice) src.classList.add('sideways')
    src.style.width = width + 'px'
    src.style.height = (ice ? end.width : end.height) + 'px'
    layer.append(src)
    return src
  }
  const pose = (x: number, y: number, z: number, roll: number, tilt = 0) =>
    `translate(${x}px,${y}px) translate(-50%,-50%) perspective(660px) rotate(${roll}deg) rotateY(${tilt}deg) scale(${z})`
  if (start) {
    const svg = document.createElementNS(svgNS, 'svg')
    layer.append(svg)
    trace(svg, moves, `M${x} ${y} Q${(x + tx) / 2} ${(y + ty) / 2 + 2 * bend} ${tx} ${ty}`,
      22, build ? 200 : 368)
  }
  let wire: HTMLElement | undefined
  let landing: number
  if (build) {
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
          size + (1 - size) * u + .13 * bow,
          -4 * (1 - u) + (ice ? 90 * u : 0) + 7 * bow, 13 * bow),
      }
    })
    fx(tile(), frames, landing, 0, 'linear')
    fx(art, [{ opacity: 0 }, { opacity: 1, scale: .986, offset: .36 }, {}], 105, landing - 34)
  }
  // Include controls that a later snapshot mounts while the art is
  // travelling. The landing button itself always accepts input.
  card.dataset.installing = ''
  const arrival = moves.at(-1)!
  arrival.onfinish = () => { delete card.dataset.installing }
  const color = event.side === 'corp' ? '#ffb879' : '#73f5d7'
  moves.push(boardFlash(card, { color, style: 'rim', ms: 230, delay: landing - 36, peak: .24, easing: 'ease-out' }))
  for (const a of moves) a.id = 'boardMotion'
  return clearOnInteraction(moves.at(-1)!, () => {
    arrival.onfinish = null
    delete card.dataset.installing
    layer.remove()
    wire?.remove()
    for (const move of moves) move.cancel()
  }, card)
}

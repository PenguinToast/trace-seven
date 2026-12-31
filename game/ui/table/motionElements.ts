import { originalArt, type Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import type { Face, Side } from '../../types.ts'
import { settledBox } from './glide.ts'
import { faceArt } from './presentation.ts'

export const svgNS = 'http://www.w3.org/2000/svg'
export const midX = (r: DOMRect) => r.left + r.width / 2
export const midY = (r: DOMRect) => r.top + r.height / 2

export { cardSurface as flightTile } from '../cards/cardArt.ts'

// A flight or a rez can replace the generic CSS entrance. Leave all
// other effects on the surface alone, including live hover transitions.
export function cancelCardFlip(art: Element, pendingOnly = false) {
  for (const move of art.getAnimations())
    if (move instanceof CSSAnimation && move.animationName === 'cardFlip' && (!pendingOnly || move.pending))
      move.cancel()
}

export function hostedSelector(uid: string) {
  return '.hostTab[data-hosting~="' + CSS.escape(uid) + '"]'
}

// A given public handle has either its own face or an attachment tab.
// Keep the pair scoped together when qualifying it with a board region.
export function installedSelector(uid: string) {
  return ':is(.face[data-uid="' + CSS.escape(uid) + '"], ' + hostedSelector(uid) + ')'
}

// Identities and scored cards can also start runs or place counters.
export function boardSource(table: Element, uid: string) {
  return table.querySelector(':is(.arena, .pilot) [data-uid="' + CSS.escape(uid) + '"], .arena ' + hostedSelector(uid))
}

type Flash = {
  color: string
  style?: 'tint' | 'wash' | 'readout' | 'ring' | 'rim' | 'halo' | 'portrait'
  ms: number
  delay?: number
  peak?: number
  easing?: string
}

// Keep the light on its moving target. Fading a single painted layer
// avoids animating inherited shadows through a whole card or readout.
export function boardFlash(target: Element, { color, style = 'wash', ms, delay = 0, peak, easing }: Flash) {
  const light = document.createElement('mark')
  light.className = 'boardFlash'
  light.dataset.motionLayer = ''
  light.setAttribute('aria-hidden', 'true')
  light.dataset.light = style
  light.style.setProperty('--flash-color', color)
  if (style === 'readout' && target.textContent) light.dataset.value = target.textContent
  target.append(light)
  const frames = peak === undefined ? [{ opacity: 1 }, { opacity: 0 }]
    : [{ opacity: 0 }, { opacity: 1, offset: peak }, { opacity: 0 }]
  const move = light.animate(frames, { duration: duration(ms), delay: duration(delay), easing })
  // A flight may also own onfinish to clean up the rest of its layers.
  const remove = () => light.remove()
  move.addEventListener('finish', remove)
  move.addEventListener('cancel', remove)
  return move
}

// A pinned hand is outside the mat's scrollport. Its own edges clip
// arrivals and departures, even when the board above it has scrolled.
export function dockedHandBounds(hand: Element | null) {
  if (hand && getComputedStyle(hand).position === 'absolute') return hand.getBoundingClientRect()
}

// On small boards either end can be in a scrolled-away part of the
// rig, server or decision panel. Never draw a line to a different card.
export function visibleBox(el: Element | null | undefined, box = el?.getBoundingClientRect(), settled = false) {
  if (!el || !box) return
  const inside = (r: DOMRect) => midX(box) >= r.left && midX(box) < r.right &&
    midY(box) >= r.top && midY(box) < r.bottom
  if (!box.width || !inside(new DOMRect(0, 0, innerWidth, innerHeight))) return
  for (const selector of ['.rig, .serverrow, .task, .recapScroll, .panel, .pilot, .hostFanScroll, dialog', '.arena, .desk, .players']) {
    const parent = el.closest(selector)
    // A desktop fan can occupy the gap in the navigation bar, beyond
    // the mat's top edge. On scrolling mats keep the usual clip test.
    if (parent?.matches('.arena') && el.closest('.table[data-hand-grid] .opponentHand')) continue
    const dock = parent?.matches('.arena') ? dockedHandBounds(el.closest('.hand')) : undefined
    if (parent && !inside(dock ?? (settled ? settledBox(parent) : parent.getBoundingClientRect()))) return
  }
  return box
}

// The fan is a portal. Only the exact copy inside its scrollport can
// replace the shared tab, and a fan hidden by a decision can't take a hit.
export function visibleFanCard(uid: string) {
  const card = document.querySelector('.hostFan:not([data-yield]) .face[data-uid="' + CSS.escape(uid) + '"]')
  return card && visibleBox(card) ? card : undefined
}

export function trace(svg: SVGSVGElement, moves: Animation[], d: string, delay: number, ms: number) {
  for (const width of [7, 2]) {
    const path = document.createElementNS(svgNS, 'path')
    path.setAttribute('d', d)
    path.setAttribute('pathLength', '100')
    path.setAttribute('stroke-width', String(width))
    svg.append(path)
    const opacity = width > 2 ? .24 : 1
    moves.push(path.animate([
      { strokeDashoffset: 100, opacity: 0 },
      { strokeDashoffset: 75, opacity, offset: .15 },
      { strokeDashoffset: 0, opacity, offset: .57 },
      { strokeDashoffset: -100, opacity: 0 },
    ], { duration: duration(ms), delay: duration(delay) }))
  }
}

// Recreate only what this seat saw before the reveal. The back belongs
// to the source deck, even when an agenda flies to the Runner's score area.
export function previousFace(owner: Side, old?: Face, cardArt: Artwork = originalArt) {
  const art = old && faceArt(old)
  if (art) {
    const image = document.createElement('img')
    image.src = cardArt(art)
    const back = old.facedown ? document.createElement('span') : image
    back.className = 'cardart'
    if (old.facedown) {
      back.dataset.facedown = 'true'
      back.append(image)
    }
    return back
  }
  const sleeve = document.querySelector(`[data-motion-backs] [data-side="${owner}"]`)!
  return sleeve.cloneNode(true) as HTMLElement
}

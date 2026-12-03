import { originalArt, type Artwork } from '../cards/artwork.ts'
import { duration } from '../animationSpeed.ts'
import type { Face, Side } from '../../types.ts'
import { boardPanning } from './focus.ts'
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
  style?: 'wash' | 'readout' | 'ring' | 'rim' | 'halo' | 'portrait'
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

// A new decision can shrink the mat or scroll a guided target into view.
// Wait for that scroll, but handle early input just as during flight.
export function afterBoardScroll(target: HTMLElement | HTMLElement[], start: () => (() => void) | undefined) {
  const still = () => document.documentElement.classList.contains('still')
  if (still()) return
  const elements = Array.isArray(target) ? target : [target]
  for (const el of elements) el.dataset.preparing = ''
  let clear: (() => void) | undefined
  const preparing = new AbortController()
  const stop = () => {
    preparing.abort()
    cancelAnimationFrame(frame)
    for (const el of elements) delete el.dataset.preparing
    clear?.()
  }
  for (const name of ['pointerdown', 'keydown'])
    window.addEventListener(name, stop, { capture: true, signal: preparing.signal })
  function settled() {
    if (boardPanning()) {
      frame = requestAnimationFrame(settled)
      return
    }
    frame = requestAnimationFrame(() => {
      if (boardPanning()) return settled()
      preparing.abort()
      for (const el of elements) delete el.dataset.preparing
      if (!still() && elements.every(el => el.isConnected)) clear = start()
    })
  }
  let frame = requestAnimationFrame(settled)
  return stop
}

// On small boards either end can be in a scrolled-away part of the
// rig, server or decision panel. Never draw a line to a different card.
export function visibleBox(el: Element | null | undefined, box = el?.getBoundingClientRect()) {
  if (!el || !box) return
  const inside = (r: DOMRect) => midX(box) >= r.left && midX(box) < r.right &&
    midY(box) >= r.top && midY(box) < r.bottom
  if (!box.width || !inside(new DOMRect(0, 0, innerWidth, innerHeight))) return
  for (const selector of ['.rig, .serverrow, .task, .panel, .pilot', '.arena, .desk, .players']) {
    const parent = el.closest(selector)
    if (parent && !inside(parent.getBoundingClientRect())) return
  }
  return box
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
    const back = document.createElement('img')
    back.className = 'cardart'
    back.src = cardArt(art)
    if (old.facedown) back.dataset.facedown = 'true'
    return back
  }
  const sleeve = document.querySelector(`[data-motion-backs] [data-side="${owner}"]`)!
  return sleeve.cloneNode(true) as HTMLElement
}

// Staggered flights may have several destinations with different durations.
export function clearFlight(layer: Element | Element[], moves: Animation[], ...anchors: Element[]) {
  for (const move of moves) move.id = 'boardMotion'
  const end = (a: Animation) => a.effect!.getComputedTiming().endTime!
  const last = moves.reduce((a, b) => end(a) > end(b) ? a : b)
  return clearOnInteraction(last, () => {
    for (const move of moves) move.cancel()
    if (Array.isArray(layer)) layer.forEach(node => node.remove())
    else layer.remove()
  }, ...anchors)
}

// Screen coordinates expire as soon as the layout or decision changes.
export function clearOnInteraction(last: Animation, remove: () => void, ...anchors: Element[]) {
  const listeners = new AbortController()
  const clear = () => {
    if (listeners.signal.aborted) return
    listeners.abort()
    remove()
  }
  last.oncancel = last.onfinish = clear
  // A result can scroll the inert mat underneath it. For a flight
  // only the landing anchor still depends on scrolling.
  window.addEventListener('scroll', event => {
    const el = event.target
    if (!anchors.length || !(el instanceof Element) || anchors.some(anchor => el.contains(anchor))) clear()
  }, { signal: listeners.signal, capture: true })
  for (const name of ['resize', 'pointerdown', 'keydown'])
    window.addEventListener(name, clear, { signal: listeners.signal, capture: true })
  return clear
}

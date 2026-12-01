import { duration } from '../animationSpeed.ts'
import type { Face, Side } from '../../types.ts'
import { boardPanning } from './focus.ts'
import { faceArt } from './presentation.ts'

export const svgNS = 'http://www.w3.org/2000/svg'
export const midX = (r: DOMRect) => r.left + r.width / 2
export const midY = (r: DOMRect) => r.top + r.height / 2

// Flights move the entire card. Other feedback, including access
// and counter trails, targets the exposed part of a stacked card.
export function flightTile(el: Element) {
  return el.closest('.rootStack, [data-rig-stack="strip"], .site[data-copy-strip]')
    ? el.querySelector('.cardart, .cardback') ?? el : el
}

// A new decision can shrink the mat or scroll a guided target into view.
// Wait for that scroll, but handle early input just as during flight.
export function afterBoardScroll(el: HTMLElement, start: () => (() => void) | undefined) {
  const still = () => document.documentElement.classList.contains('still')
  if (still()) return
  el.dataset.preparing = ''
  let clear: (() => void) | undefined
  const preparing = new AbortController()
  const stop = () => {
    preparing.abort()
    cancelAnimationFrame(frame)
    delete el.dataset.preparing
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
      delete el.dataset.preparing
      if (!still() && el.isConnected) clear = start()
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
  for (const selector of ['.rig, .serverrow, .task, .panel, .pilot', '.arena, .desk']) {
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
export function previousFace(owner: Side, old?: Face) {
  const art = old && faceArt(old)
  if (art) {
    const back = document.createElement('img')
    back.className = 'cardart'
    back.src = art
    if (old.facedown) back.dataset.facedown = 'true'
    return back
  }
  const sleeve = document.querySelector(`[data-motion-backs] [data-side="${owner}"]`)!
  return sleeve.cloneNode(true) as HTMLElement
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

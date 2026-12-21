import { paneBounds } from '../paneBounds.ts'
import { settledBox } from './glide.ts'

type Area = ReturnType<typeof paneBounds>
type Edge = 'left' | 'right' | 'above' | 'below'
export type Placement = { edge: Edge; x: number; y: number; size: number; tight: boolean }
const gap = 7

function clear(area: Area, block: DOMRect) {
  if (!block.width || !block.height ||
      area.right <= block.left || area.left >= block.right ||
      area.bottom <= block.top || area.top >= block.bottom) return [area]
  return [
    { ...area, right: block.left - gap },
    { ...area, left: block.right + gap },
    { ...area, bottom: block.top - gap },
    { ...area, top: block.bottom + gap },
  ].filter(a => a.right - a.left >= 120 && a.bottom - a.top >= 100)
}

// Use the actual controls, independent of phase, preferred hand, safe
// area or fold. The card preview shares these exclusions and adds the fan.
export const decisionAreas = '.task, .basicActions, .choiceReader'
export function freeRegions(anchor: DOMRect, exclude?: DOMRect) {
  let regions = [paneBounds(anchor)]
  for (const el of document.querySelectorAll(decisionAreas)) {
    // The task can still be gliding. Reserve its final position
    // without polling the animated transform on every frame.
    const control = settledBox(el)
    regions = regions.flatMap(area => clear(area, control))
  }
  return exclude ? regions.flatMap(area => clear(area, exclude)) : regions
}

const clamp = (x: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, x))

// First fit beside the host at full size. On a small screen prefer a
// shorter row over hiding the host. A long tree wraps or scrolls within
// the remaining space. Keep the same edge when cards leave the fan.
export function placeFan(panel: HTMLElement, a: DOMRect, previous?: Placement, reviewing = false) {
  const scroll = panel.querySelector<HTMLElement>('.hostFanScroll')!
  const count = Math.min(scroll.childElementCount, 4)
  const regions = freeRegions(a)
  const preferred = previous?.edge
  const edges: Edge[] = ['right', 'left', 'above', 'below']
  const rank = (edge: Edge) => edge === preferred ? -1 : edges.indexOf(edge)
  const normal = clamp(Math.min(.36 * innerWidth, .44 * innerHeight), 116, 166)
  const footer = panel.querySelector('.hostAction')?.getBoundingClientRect().height ?? 0
  const available = (area: Area) => {
    const width = area.right - area.left, height = area.bottom - area.top
    // Two lines of chrome plus the compact row padding. Very short
    // panels can scroll, keeping the close button fixed.
    const byHeight = Math.max(95, height - footer - 78)
    const byWidth = (width - 26 - 10 * (count - 1)) / (.715 * count)
    return Math.min(previous?.size ?? normal, byHeight, byWidth)
  }
  const sides = regions.flatMap(area => {
    const beside = {
      right: { ...area, left: Math.max(area.left, a.right + gap) },
      left: { ...area, right: Math.min(area.right, a.left - gap) },
      above: { ...area, bottom: Math.min(area.bottom, a.top - gap) },
      below: { ...area, top: Math.max(area.top, a.bottom + gap) },
    }
    return edges.map(edge => ({ area: beside[edge], edge }))
      .filter(({ area }) => area.right - area.left >= 150 && area.bottom - area.top >= 165)
  })
  const sizeOrder = (r: Area, s: Area) => available(s) - available(r)
  sides.sort((r, s) => sizeOrder(r.area, s.area) || rank(r.edge) - rank(s.edge))
  regions.sort(sizeOrder)
  const side = sides[0] && available(sides[0].area) >= 95 ? sides[0] : undefined
  // With no usable room, an explicit review takes precedence. A tap
  // can still open the fan to read a child on a very short display.
  panel.toggleAttribute('data-yield', !regions.length && reviewing)
  const area = side?.area ?? regions[0] ?? paneBounds(a)
  const edge = side?.edge ?? preferred ?? 'right'
  const { left, right, top, bottom } = area
  const size = Math.max(95, available(area))
  const width = Math.min(right - left, 552)
  panel.style.maxWidth = width + 'px'
  panel.style.maxHeight = bottom - top + 'px'
  panel.style.setProperty('--h', size + 'px')
  const tight = !!previous?.tight || size < normal || bottom - top < normal + 90 + footer ||
    width < count * (.715 * size + 14) + 20
  panel.toggleAttribute('data-tight', tight)
  scroll.toggleAttribute('data-scroll', scroll.scrollHeight > scroll.clientHeight + 1)
  const { width: w, height: h } = panel.getBoundingClientRect()
  const x = edge === 'right' ? a.right + gap : edge === 'left' ? a.left - w - gap : a.left + (a.width - w) / 2
  const y = edge === 'above' ? a.top - h - gap : edge === 'below' ? a.bottom + gap : a.top
  // When an action shrinks the task, leave the next target under the
  // pointer. Only move as far as necessary if controls expand.
  const l = clamp(previous?.x ?? x, left, right - w)
  const t = clamp(previous?.y ?? y, top, bottom - h)
  panel.style.left = l + 'px'
  panel.style.top = t + 'px'
  return { edge, x: l, y: t, size, tight }
}

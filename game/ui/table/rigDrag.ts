import type { KeyboardEvent } from 'react'
import { moveStack } from './rigOrder.ts'
import type { BoardControls } from './useTableControls.ts'

// On release, glide the moved card from under the pointer while its
// neighbors glide from their previous slots.
export const rigLandings = new WeakMap<HTMLElement, DOMRect>()

// Hit-test the stationary stack boxes, not lifted art or moving copy strips.
// A drop in the middle of a neighbor moves past it in the drag direction.
export function rigDrag(face: HTMLElement, orderRig: BoardControls['orderRig']) {
  const origin = face.closest<HTMLElement>('.rigStack')
  const row = origin?.closest<HTMLElement>('[data-reorder]')
  if (!row || !origin) return
  const type = row.dataset.reorder!
  const stacks = [...row.querySelectorAll<HTMLElement>('.rigStack')]
  const from = stacks.indexOf(origin)
  let marker: HTMLElement | undefined
  let gap = -1

  function move(to: number) {
    const handles = stacks.map(stack => [...stack.querySelectorAll<HTMLElement>('.face[data-uid]')].map(el => el.dataset.uid!))
    const next = moveStack(handles, from, to)
    if (next) orderRig(type, next)
  }

  function aim(p: PointerEvent) {
    const { clientX: x, clientY: y } = p
    let next = -1, nearest = Infinity
    if (row!.contains(document.elementFromPoint(x, y))) {
      for (const [i, stack] of stacks.entries()) {
        const b = stack.getBoundingClientRect()
        const distance = Math.hypot(Math.max(b.left - x, x - b.right, 0), Math.max(b.top - y, y - b.bottom, 0))
        if (distance >= nearest) continue
        nearest = distance
        next = i + Number(x > b.left + b.width * (i < from ? .65 : .35))
      }
    }
    if (next === from || next === from + 1) next = -1
    if (gap !== next) {
      if (marker) delete marker.dataset.insert
      gap = next
      marker = stacks[gap > from ? gap - 1 : gap]
      if (marker) marker.dataset.insert = gap > from ? 'after' : 'before'
    }
    return gap !== -1
  }

  return {
    aim,
    drop: (box: DOMRect) => {
      if (!document.documentElement.classList.contains('still')) rigLandings.set(face.parentElement!, box)
      move(gap)
    },
    step: (right: boolean) => move(right ? from + 2 : from - 1),
    clear: () => { if (marker) delete marker.dataset.insert },
  }
}

export function rigKeys(e: KeyboardEvent, orderRig: BoardControls['orderRig']) {
  if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey || !['ArrowLeft', 'ArrowRight'].includes(e.key)) return
  const face = e.target as HTMLElement
  if (!face.matches('.face')) return
  const drag = rigDrag(face, orderRig)
  if (!drag) return
  e.preventDefault()
  e.stopPropagation()
  drag.step(e.key === 'ArrowRight')
  requestAnimationFrame(() => {
    if (!face.isConnected) return
    face.focus({ preventScroll: true })
    face.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  })
}

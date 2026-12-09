import type { KeyboardEvent } from 'react'
import { glide } from './glide.ts'
import { moveStack } from './rigOrder.ts'
import type { BoardControls } from './useTableControls.ts'

// Hand off each card's current visual position to the normal board animation
// when React commits the order. Neighbors may still be sliding on release.
export const rigLandings = new WeakMap<HTMLElement, DOMRect>()

// Let flexbox place the actual stacks, including wide copies and wrapped
// lines. Only CSS order changes during the preview. Never move React's nodes.
export function rigDrag(face: HTMLElement, orderRig: BoardControls['orderRig']) {
  const origin = face.closest<HTMLElement>('.rigStack')
  const row = origin?.closest<HTMLElement>('[data-reorder]')
  if (!row || !origin) return
  const type = row.dataset.reorder!
  const stacks = [...row.querySelectorAll<HTMLElement>('.rigStack')]
  const from = stacks.indexOf(origin)
  const rig = row.closest<HTMLElement>('.rig')!
  const reduced = () => document.documentElement.classList.contains('still')
  let initial: ReturnType<typeof measure> | undefined
  let gap = -1

  // Keep hit areas fixed relative to the scrolling mat. Hit testing the
  // moving cards would change the target even with a stationary pointer.
  function measure() {
    const box = rig.getBoundingClientRect()
    return {
      x: box.left - rig.scrollLeft, y: box.top - rig.scrollTop,
      row: row!.getBoundingClientRect(), slots: stacks.map(el => el.getBoundingClientRect()),
    }
  }

  function preview(next: number, commit = false) {
    if (gap === next) return
    gap = next
    const before = !commit && !reduced() && stacks.map(stack => stack.getBoundingClientRect())
    const slides = stacks.flatMap(stack => stack.getAnimations()).filter(anim => anim.id === 'boardMotion')
    for (const slide of slides) slide.cancel()
    origin!.toggleAttribute('data-insert', next !== -1)
    // Leave an odd number between each pair of stacks for the lifted one.
    for (const [i, stack] of stacks.entries())
      stack.style.order = next === -1 ? '' : String(i === from ? next * 2 - 1 : i * 2)
    if (!before) return
    const after = stacks.map(stack => stack.getBoundingClientRect())
    for (const [i, stack] of stacks.entries()) {
      if (stack !== origin) glide(stack, undefined, before[i].x - after[i].x, before[i].y - after[i].y, 145)
    }
  }

  function move(to: number) {
    const handles = stacks.map(stack => [...stack.querySelectorAll<HTMLElement>('.face[data-uid]')].map(el => el.dataset.uid!))
    const next = moveStack(handles, from, to)
    if (next) orderRig(type, next)
  }

  function aim(p: PointerEvent) {
    initial ??= measure()
    const box = rig.getBoundingClientRect()
    const x = p.clientX - (box.left - rig.scrollLeft - initial.x)
    const y = p.clientY - (box.top - rig.scrollTop - initial.y)
    const { row, slots } = initial
    let next = -1, nearest = Infinity
    if (x >= row.left && x < row.right && y >= row.top && y < row.bottom &&
        rig.contains(document.elementFromPoint(p.clientX, p.clientY))) {
      for (const [i, b] of slots.entries()) {
        const distance = Math.hypot(Math.max(b.left - x, x - b.right, 0), Math.max(b.top - y, y - b.bottom, 0))
        if (distance >= nearest) continue
        nearest = distance
        // Aim at the center of a neighbor to slide past it in either direction.
        next = i + Number(x > b.left + b.width * (i < from ? .65 : .35))
      }
    }
    preview(next === from || next === from + 1 ? -1 : next)
    return gap !== -1
  }

  return {
    aim,
    drop: (box: DOMRect) => {
      if (!reduced()) {
        for (const piece of row.querySelectorAll<HTMLElement>('.rigStack > .cardWrap'))
          rigLandings.set(piece, piece === face.parentElement ? box : piece.getBoundingClientRect())
      }
      const target = gap
      preview(-1, true)
      move(target)
    },
    step: (right: boolean) => move(right ? from + 2 : from - 1),
    clear: () => preview(-1),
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

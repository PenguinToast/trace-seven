import type { KeyboardEvent } from 'react'
import { flushSync } from 'react-dom'
import { glide } from './glide.ts'
import { moveRig } from './rigOrder.ts'
import type { BoardControls } from './useTableControls.ts'

// Hand each displayed position back to the board animation on release.
export const rigLandings = new WeakMap<HTMLElement, DOMRect>()
export type RigPreview = { moving: string[]; rows?: string[][]; newRow: boolean }
type Preview = (preview?: RigPreview) => void

function handles(el: Element) {
  return [...el.querySelectorAll<HTMLElement>('.rigStack > .cardWrap > .face')].map(face => face.dataset.uid!)
}

function slot(el: HTMLElement) {
  return { el, box: el.getBoundingClientRect(), ids: handles(el) }
}

function distance(box: DOMRect, x: number, y: number) {
  return Math.hypot(Math.max(box.left - x, x - box.right, 0), Math.max(box.top - y, y - box.bottom, 0))
}

// Freeze the drop zones before sliding neighbors. React renders the same
// grouped layout for the preview and the final order, without moving DOM
// nodes behind its back. A drag never writes a preference before release.
export function rigDrag(origin: HTMLElement, orderRig: BoardControls['orderRig'], show?: Preview) {
  const group = origin.closest<HTMLElement>('.rigGroup')
  const header = origin.matches('.rigLabel')
  const block = header ? group : origin.closest<HTMLElement>('.rigStack')
  if (!block || !group?.querySelector('[data-reorder]')) return
  const rig = group.closest<HTMLElement>('.rig')!
  const moving = handles(block)
  const uid = origin.dataset.uid ?? moving[0]
  const reduced = () => document.documentElement.classList.contains('still')
  let initial: ReturnType<typeof measure> | undefined
  let proposed: string[][] | undefined
  let landingTop: number | undefined
  let last = ''

  function measure() {
    const bands = [...rig.querySelectorAll<HTMLElement>('.rigRow')]
    const groups = bands.flatMap((band, row) =>
      [...band.querySelectorAll<HTMLElement>('.rigGroup')].map(el => ({
        ...slot(el), row, type: el.dataset.type,
        top: el.querySelector('.rigCards')!.getBoundingClientRect().top,
        stacks: [...el.querySelectorAll<HTMLElement>('.rigStack')].map(slot),
      })))
    const box = rig.getBoundingClientRect()
    return {
      x: box.left - rig.scrollLeft, y: box.top - rig.scrollTop,
      groups, rows: bands.map(handles), newRow: rig.querySelector('.rigNewRow')!.getBoundingClientRect(),
    }
  }
  function preview(next?: string[][], newRow = false) {
    if (!newRow || !next) landingTop = undefined
    const key = JSON.stringify(next ?? [])
    if (key === last) return
    last = key
    proposed = next
    const positions = new Map<string, DOMRect>()
    if (!reduced()) for (const stack of rig.querySelectorAll<HTMLElement>('.rigStack')) {
      positions.set(handles(stack)[0], stack.getBoundingClientRect())
      for (const slide of stack.getAnimations()) if (slide.id === 'boardMotion') slide.cancel()
    }
    flushSync(() => show?.({ rows: next, moving, newRow }))
    if (!positions.size) return
    for (const stack of rig.querySelectorAll<HTMLElement>('.rigStack:not([data-moving])')) {
      const start = positions.get(handles(stack)[0])
      const end = stack.getBoundingClientRect()
      if (start) glide(stack, undefined, start.left - end.left, start.top - end.top, 145)
    }
  }
  function aim(p: PointerEvent) {
    if (!initial) {
      preview()
      initial = measure()
    }
    const hit = document.elementFromPoint(p.clientX, p.clientY)
    if (!rig.contains(hit)) {
      preview()
      return false
    }
    const box = rig.getBoundingClientRect()
    const x = p.clientX - (box.left - rig.scrollLeft - initial.x)
    const y = p.clientY - (box.top - rig.scrollTop - initial.y)
    const { groups, rows, newRow } = initial
    const bar = hit?.closest('.rigNewRow')
    // Inserting the row can scroll the mat and move the rig under a
    // stationary finger. Keep the screen edge the player actually crossed
    // as well as the original edge in rig coordinates until they leave.
    if (bar || (landingTop !== undefined && (p.clientY >= landingTop || y >= newRow.top))) {
      if (bar) landingTop ??= bar.getBoundingClientRect().top
      preview(moveRig(rows, moving, rows.length, 0), true)
    } else {
      const nearest = <T extends { box: DOMRect }>(items: T[]) =>
        items.reduce((a, b) => distance(b.box, x, y) < distance(a.box, x, y) ? b : a)
      const to = nearest(groups)
      if (distance(to.box, x, y) > 22) {
        preview()
        return false
      }
      // Another type receives a neighboring bracket. Within a type,
      // the header targets the beginning or end, a card its own slot.
      const target = header || to.type !== group!.dataset.type || y < to.top ? to : nearest(to.stacks)
      const row = rows[to.row]
      const index = row.indexOf(target.ids[0])
      const from = row.indexOf(moving[0])
      const bias = from < 0 || target.ids.includes(moving[0]) ? .5 : index < from ? .65 : .35
      const after = x > target.box.left + bias * target.box.width
      preview(moveRig(rows, moving, to.row, index + (after ? target.ids.length : 0)))
    }
    return !!proposed
  }
  function restoreFocus() {
    requestAnimationFrame(() => {
      const face = rig.querySelector<HTMLElement>('.face[data-uid="' + CSS.escape(uid) + '"]')
      const el = header ? face?.closest('.rigGroup')?.querySelector<HTMLElement>('.rigLabel') : face
      el?.focus({ preventScroll: true })
      el?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    })
  }
  return {
    aim, uid, header,
    drop: (box: DOMRect) => {
      if (!proposed) return
      if (!reduced()) {
        for (const piece of rig.querySelectorAll<HTMLElement>('.rigStack > .cardWrap')) {
          const held = !header && piece.querySelector<HTMLElement>('.face')?.dataset.uid === uid
          rigLandings.set(piece, held ? box : piece.getBoundingClientRect())
        }
        for (const stack of rig.querySelectorAll<HTMLElement>('.rigStack')) {
          for (const slide of stack.getAnimations()) if (slide.id === 'boardMotion') slide.cancel()
        }
      }
      orderRig(proposed)
      restoreFocus()
    },
    step: (direction: string) => {
      const { rows, groups } = measure()
      const current = groups.find(g => g.el === group)!
      let row = current.row, gap = 0
      if (direction === 'ArrowUp' || direction === 'ArrowDown') {
        row += direction === 'ArrowUp' ? -1 : 1
        gap = rows[row]?.length ?? 0
      } else {
        const right = direction === 'ArrowRight'
        const adjacent = rows[row][right ? rows[row].indexOf(moving[moving.length - 1]) + 1 : rows[row].indexOf(moving[0]) - 1]
        if (!adjacent) return
        const to = groups.find(g => g.ids.includes(adjacent))!
        const target = header || to.type !== current.type ? to : to.stacks.find(s => s.ids.includes(adjacent))!
        gap = rows[row].indexOf(target.ids[0]) + (right ? target.ids.length : 0)
      }
      const next = moveRig(rows, moving, row, gap)
      if (next) orderRig(next)
      restoreFocus()
    },
    clear: () => { if (initial) show?.() },
  }
}

export function rigKeys(e: KeyboardEvent, orderRig: BoardControls['orderRig']) {
  if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey || !['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return
  const target = e.target as HTMLElement
  if (!target.matches('.face, .rigLabel')) return
  const drag = rigDrag(target, orderRig)
  if (!drag) return
  e.preventDefault()
  e.stopPropagation()
  drag.step(e.key)
}

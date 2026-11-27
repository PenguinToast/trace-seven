import { useLayoutEffect, useRef } from 'react'
import { glide, type Glide } from './glide.ts'
import type { BoardControls } from './useTableControls.ts'

type Slot = { x: number; y: number; size: number; height?: number; site?: HTMLElement; glide?: Glide }

// Measure layout offsets, unaffected by scroll, hover, ice rotation or
// any glide in progress. The title end anchors each server; cards move
// with the frame plus any change of position inside it.
function layout(row: HTMLElement, corp: boolean) {
  const slots = new Map<HTMLElement, Slot>()
  for (const site of row.querySelectorAll<HTMLElement>('section.site')) {
    if (!site.offsetWidth || !site.offsetHeight) continue
    const x = site.offsetWidth / 2
    const y = corp ? site.offsetHeight : 0
    slots.set(site, { x: site.offsetLeft + x, y: site.offsetTop + y, size: 1 })
    for (const frame of site.querySelectorAll<HTMLElement>('.siteFrame, .siteRim')) {
      slots.set(frame, { site, x: 0, y: 0, size: 2 * x, height: site.offsetHeight })
    }
    // As the root grows, move the empty bank and its divider with the
    // frame. Occupied banks already animate each piece of ice below.
    const empty = site.querySelector<HTMLElement>('.icebank:has(> small)')
    if (empty) {
      const divider = empty.offsetTop + (corp ? empty.offsetHeight : 0)
      slots.set(empty, { site, x: 0, y: divider - y, size: 1 })
    }
    for (const piece of site.querySelectorAll<HTMLElement>('.cardWrap, .node')) {
      const height = piece.offsetHeight
      if (!height) continue
      const node = piece.matches('.node')
      const size = node ? 1 : height
      const anchor = node || piece.closest('.icebank') ? height / 2 : corp ? height : 0
      // A root's hit area narrows under the next card. Track the
      // unchanged left edge of its art when the stack grows or shrinks.
      const dx = !node && piece.closest('.roots') ? 0 : piece.offsetWidth / 2
      slots.set(piece, { site, x: piece.offsetLeft + dx - x, y: piece.offsetTop + anchor - y, size })
    }
  }
  return slots
}

export function useServerMotion({ siteRow, menu, timeline, v }: BoardControls) {
  const last = useRef<{ key: string; slots: Map<HTMLElement, Slot> } | undefined>(undefined)
  useLayoutEffect(() => {
    const row = siteRow.current!
    // Arming an install changes the layout without a new snapshot.
    // Let focus, scrolling and selection cleanup finish before moving
    // any pieces, so they always work with the final target positions.
    let skip = false
    queueMicrotask(() => {
      if (skip) return
      const key = timeline + '/' + row.clientWidth + '/' + innerHeight
      const previous = last.current
      const still = row.closest('.still, .replay')
      const slots = still ? new Map<HTMLElement, Slot>() : layout(row, v.side === 'corp')
      last.current = { key, slots }
      if (!previous) return
      for (const [el, slot] of previous.slots)
        if (key !== previous.key || !slots.has(el)) slot.glide?.move.cancel()
      if (key !== previous.key) return
      // Keep interaction targets responsive independently of playback speed.
      const ms = 175
      for (const [el, slot] of slots) {
        const old = previous.slots.get(el)
        if (old) {
          slot.glide = glide(el, old.glide, old.x - slot.x, old.y - slot.y, ms,
            old.size / slot.size, slot.height && old.height ? old.height / slot.height : undefined)
        } else if (!slot.site && previous.slots.size) {
          // The centrals are still sliding out of this new remote's space.
          el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: ms }).id = 'boardMotion'
        } else if (slot.site && el.matches('.cardWrap')) {
          // An incoming card has its own flight to the final slot. Hold
          // that endpoint still as the surrounding server settles.
          const frame = slots.get(slot.site)?.glide
          if (!frame || frame.move.playState !== 'running') continue
          slot.glide = glide(el, undefined, -frame.x, -frame.y, ms)
          if (slot.glide) slot.glide.move.currentTime = frame.move.currentTime
        }
      }
    })
    return () => { skip = true }
  }, [siteRow, menu, timeline, v.side])
}

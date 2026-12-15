import { useLayoutEffect, useRef, type RefObject } from 'react'
import { rival } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { trackGlide } from './glide.ts'

type Slot = { el: HTMLElement; x: number; y: number; height: number; pose: string; move?: Animation }
type Fan = { row: HTMLElement | null; key: string; width: number; count: number; slots: Slot[] }

// Server motion moves the row itself. Measure inside it, from the top
// center, using each card's pivot (the center of a face, bottom of a back).
function slot(row: HTMLElement, el: HTMLElement, hidden: boolean): Slot {
  const x = el.offsetLeft + (hidden ? el.parentElement!.offsetLeft : 0) + (el.offsetWidth - row.offsetWidth) / 2
  const y = el.offsetTop + (hidden ? el.parentElement!.offsetTop + el.offsetHeight : el.offsetHeight / 2)
  return { el, x, y, height: el.offsetHeight, pose: getComputedStyle(el).transform }
}

function settle(old: Fan, next: Fan, hidden: boolean, preparing: boolean) {
  // A hidden draw or loss starts at the middle of the fan. Match the
  // surviving backs from the two outer edges, without any card handles.
  const before = old.slots.length, after = next.slots.length
  const common = Math.min(before, after)
  const left = Math.floor(common / 2), right = common - left
  for (const [i, card] of next.slots.entries()) {
    const prior = !hidden ? old.slots.find(s => s.el === card.el)
      : i < left ? old.slots[i] : i >= after - right ? old.slots[i + before - after] : undefined
    // The overflow count replaces a sleeve. Fade it at its own size.
    if (!prior || hidden && prior.el.className !== card.el.className) {
      // A draw can mount the first card after markHandArrivals ran.
      if (preparing && (hidden || !old.count)) card.el.dataset.arrived = ''
      else if (!card.el.hasAttribute('data-arrived')) {
        card.move = card.el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: duration(145), easing: 'ease-out' })
        card.move.id = 'boardMotion'
      }
      continue
    }
    const x = prior.x - card.x, y = prior.y - card.y, zoom = prior.height / card.height
    if (!x && !y && zoom === 1 && prior.pose === card.pose) continue
    const from = `translate(${x}px, ${y}px) ${prior.pose === 'none' ? '' : prior.pose} scale(${zoom})`
    const move = card.el.animate([{ transform: from }, { transform: card.pose }], {
      duration: duration(155), easing: 'cubic-bezier(.2,.72,.3,1)',
    })
    trackGlide(card.el, { move, x, y, zoom, zoomY: zoom })
    card.move = move
  }
}

export function useOpponentMotion(table: RefObject<HTMLElement | null>, timeline: string, v: View) {
  const last = useRef<Fan | undefined>(undefined)
  useLayoutEffect(() => {
    // A count change first renders at the old card size. Wait for the
    // synchronous refit before measuring the new slots, still before paint.
    let stale = false
    queueMicrotask(() => {
      if (stale) return
      const root = table.current!
      const row = root.querySelector<HTMLElement>('.opponentHand:not([data-hq-access])')
      const old = last.current
      const key = [timeline, innerWidth, innerHeight].join('/')
      const count = v[rival(v.side)].hand.length
      const width = row?.offsetWidth ?? 0
      const hidden = row?.dataset.hand === 'hidden'
      const elements = row ? [...row.querySelectorAll<HTMLElement>(hidden ? '.opponentFan > span' : ':scope > button')] : []
      const still = root.closest('.still')
      if (!still && old && old.row === row && old.key === key && old.count === count && old.width === width &&
          old.slots.length === elements.length && old.slots.every((s, i) => s.el === elements[i] && s.height === s.el.offsetHeight)) return
      for (const card of old?.slots ?? []) {
        // A quick follow-up can interrupt a glide. Its painted transform
        // already includes the distance remaining to the previous target.
        if (card.move?.playState === 'running' && card.el.isConnected) card.pose = getComputedStyle(card.el).transform
        card.move?.cancel()
      }
      last.current = undefined
      if (still || !row && count) return
      const next = { row, key, width, count, slots: row ? elements.map(el => slot(row, el, hidden)) : [] }
      last.current = next
      if (row && old?.key === key && old.count !== count && (old.row === row || !old.count))
        settle(old, next, hidden, root.hasAttribute('data-preparing'))
    })
    return () => { stale = true }
  })
}

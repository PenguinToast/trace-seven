import { useLayoutEffect, useRef, type RefObject } from 'react'
import { rival } from '../../protocol.ts'
import type { View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { SleevePlan } from './sleeveMotion.ts'
import type { OpponentFit } from './OpponentHand.tsx'
import { trackGlide } from './glide.ts'

type Slot = { el: HTMLElement; x: number; y: number; height: number; pose: string; move?: Animation }
type Fan = { row: HTMLElement | null; key: string; width: number; depth: number; count: number; slots: Slot[] }

const sleeves = new WeakMap<HTMLElement, Slot>()

function captureGlide(card?: Slot) {
  if (card?.el.isConnected && (card.move?.playState === 'running' || card.move?.playState === 'paused'))
    card.pose = getComputedStyle(card.el).transform
}

// React removes the last back when the count falls. Its art can survive
// in an earlier slot if a different back was picked. Read it before detach.
export function trackSleeve(el: HTMLElement | null) {
  if (el) return () => captureGlide(sleeves.get(el))
}

// Server motion moves the row itself. Measure inside it, from the top
// center, using each card's pivot (the center of a face, bottom of a back).
function slot(row: HTMLElement, el: HTMLElement, hidden: boolean): Slot {
  const x = el.offsetLeft + (hidden ? el.parentElement!.offsetLeft : 0) + (el.offsetWidth - row.offsetWidth) / 2
  const y = el.offsetTop + (hidden ? el.parentElement!.offsetTop + el.offsetHeight : el.offsetHeight / 2)
  return { el, x, y, height: el.offsetHeight, pose: getComputedStyle(el).transform }
}

function settle(old: Fan, next: Fan, hidden: boolean, preparing: boolean, plan?: SleevePlan) {
  for (const [i, card] of next.slots.entries()) {
    const source = plan ? plan.slots[i] : i
    const prior = !hidden ? old.slots.find(s => s.el === card.el)
      : typeof source === 'number' ? old.slots[source] : undefined
    // The overflow count replaces a sleeve. Fade it at its own size.
    if (!prior || hidden && prior.el.className !== card.el.className) {
      // A draw can mount the first card after markHandArrivals ran.
      if (preparing && typeof source === 'string' && card.el.matches('.fanBack')) card.el.dataset.arrived = source
      else if (preparing && !hidden && !old.count) card.el.dataset.arrived = ''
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
    if (hidden) sleeves.set(card.el, card)
  }
}

export function useOpponentMotion(table: RefObject<HTMLElement | null>, timeline: string, v: View,
  change: RefObject<SleevePlan | undefined>, fit: OpponentFit | undefined, reduce: boolean) {
  const last = useRef<Fan | undefined>(undefined)
  useLayoutEffect(() => {
    // A count change first renders at the old card size. Wait for the
    // synchronous refit before measuring the new slots, still before paint.
    let stale = false
    queueMicrotask(() => {
      if (stale) return
      const plan = change.current
      change.current = undefined
      const old = last.current
      if (reduce) {
        for (const card of old?.slots ?? []) card.move?.cancel()
        last.current = undefined
        return
      }
      const root = table.current!
      const row = root.querySelector<HTMLElement>('.opponentHand:not([data-hq-access])')
      const key = [timeline, innerWidth, innerHeight].join('/')
      const count = v[rival(v.side)].hand.length
      const width = row?.offsetWidth ?? 0
      const hidden = row?.dataset.hand === 'hidden'
      // Installing ice or filling the rig can change just the visible
      // depth of the backs, even when no cards leave this hand.
      const depth = hidden ? row.offsetHeight : 0
      const elements = row ? [...row.querySelectorAll<HTMLElement>(hidden ? '.opponentFan > span' : ':scope > button')] : []
      if (!plan && old && old.row === row && old.key === key && old.count === count && old.width === width && old.depth === depth &&
          old.slots.length === elements.length && old.slots.every((s, i) => s.el === elements[i] && s.height === s.el.offsetHeight)) return
      for (const card of old?.slots ?? []) {
        // A quick follow-up can interrupt a glide. Its painted transform
        // already includes the distance remaining to the previous target.
        captureGlide(card)
        card.move?.cancel()
      }
      last.current = undefined
      if (!row && count) return
      const next = { row, key, width, depth, count, slots: row ? elements.map(el => slot(row, el, hidden)) : [] }
      last.current = next
      if (row && old?.key === key && (old.count !== count || plan || old.depth !== depth) && (old.row === row || !old.count))
        settle(old, next, hidden, root.hasAttribute('data-preparing'), plan)
    })
    return () => { stale = true }
  }, [table, timeline, v, change, fit, reduce])
}

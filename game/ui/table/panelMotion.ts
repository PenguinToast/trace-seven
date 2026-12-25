import { glide, type Glide } from './glide.ts'

type Reveal = { page: HTMLElement; center: number; height: number; pageHeight: number; glide?: Glide }
export type PanelSlot = { task: HTMLElement; sidebar: boolean; top: number; reveal?: Reveal; stop?: () => void }

// The two sides of the feed/decision boundary should travel together.
const slideTime = 180

// ResizeObserver can run a frame after the panel starts. Read and
// start the adjacent feeds in the same turn when the panel moves.
// The observers still handle independent resizes and divider drags.
const feeds = new WeakMap<Element, Set<() => void>>()
export function followPanel(el: HTMLElement, resize: () => void) {
  const desk = el.closest('.desk')
  if (!desk) return
  const listeners = feeds.get(desk) ?? new Set<() => void>()
  feeds.set(desk, listeners)
  listeners.add(resize)
  return () => { listeners.delete(resize) }
}

// Both edges of the mat can move during a quick install. The status
// may wrap below, and a temporary pile can leave the counters above.
// Read the settled geometry of just the visible page, once per update.
function fitReveal(table: HTMLElement, old?: Reveal): Reveal | undefined {
  const pool = table.querySelector<HTMLElement>('.publicPool')
  const page = pool?.querySelector('section')
  if (!pool || !page) return
  // A resize starts a new fit. Keep the size container itself when
  // more room opens up, including its compact caption and gap rules.
  if (!old) pool.style.removeProperty('--read-height')
  const height = parseFloat(getComputedStyle(pool).height)
  const pageHeight = page.offsetHeight
  if (!height || !pageHeight) return
  const center = pool.offsetTop + height / 2
  const next: Reveal = { page, center, height, pageHeight }
  if (old?.page !== page) return next
  if (height > old.height) {
    pool.style.setProperty('--read-height', old.height + 'px')
    next.height = old.height
    next.pageHeight = old.pageHeight
  }
  next.glide = glide(pool, old.glide, 0, old.center - center, slideTime, 1, old.pageHeight / next.pageHeight)
  return next
}

// Lay out at the final size. Both the sidebar and the stacked waiting
// bar can supply a stationary clip at the toolbar.
export function fitPanel(arena: HTMLElement, old?: PanelSlot) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const task = table.querySelector<HTMLElement>('.desk .task:not([hidden])')
  if (!task) return
  const slot = task.closest<HTMLElement>('.decisionSlot')
  const slotted = !!slot?.clientHeight
  const sidebar = slotted && (!task.classList.contains('opponentTask') ||
    getComputedStyle(slot).getPropertyValue('--panel-layout').trim() !== 'stacked')
  // The slot gives the settled edge even during a slide. A tally,
  // icon or late heading must not restart just one side of that slide.
  const top = (slotted ? slot : task).getBoundingClientRect().top
  const bar = slotted && !sidebar
  const reveal = bar ? fitReveal(table, old?.reveal) : undefined
  if (slotted && old?.task === task && old.top === top && old.sidebar === sidebar) {
    old.reveal = reveal
    return old
  }
  old?.stop?.()
  const next: PanelSlot = { task, sidebar, top, reveal }
  if (!old || old.sidebar !== sidebar) return next
  const distance = old.top - top
  const delta = sidebar || (bar && old.task === task) ? distance : Math.max(-4, Math.min(4, distance))
  // Back can restore the original slot before the slide's first frame.
  // The task is already there, but the feeds still have the old offsets.
  if (sidebar) feeds.get(task.closest('.desk')!)?.forEach(resize => resize())
  // The scan supplies the entrance. Keep access choices in the visible
  // part of the slot, including picks that were already face up.
  if (Math.abs(delta) < 2 || task.hasAttribute('data-accessing')) return next
  const move = glide(task, undefined, 0, delta, slideTime)
  if (move) next.stop = () => {
    next.top = top + delta * (1 - (move.move.effect?.getComputedTiming().progress ?? 1))
    move.move.cancel()
    next.stop = undefined
  }
  return next
}

// Retarget only the moving feed surfaces. On an interrupted transition
// glide includes the remaining visual offset in the next animation.
export function feedMotion() {
  const moves = new WeakMap<HTMLElement, Glide>()
  return (el: HTMLElement, dy: number) => {
    const prior = moves.get(el)
    if (el.closest('.still, .deskFeeds:has([data-dragging])')) {
      prior?.move.cancel()
      moves.delete(el)
      return
    }
    const motion = glide(el, prior, 0, dy, slideTime)
    if (motion) moves.set(el, motion)
    else moves.delete(el)
  }
}

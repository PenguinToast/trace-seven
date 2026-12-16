import { glide, type Glide } from './glide.ts'

export type PanelSlot = { task: HTMLElement; sidebar: boolean; top: number; stop?: () => void }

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

// Lay out at the final size. Where the sidebar supplies a stationary
// clip, move the live panel the full distance behind the toolbar edge.
// Compact layouts share a scrollport with the hand or pinned totals.
export function fitPanel(arena: HTMLElement, old?: PanelSlot) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const task = table.querySelector<HTMLElement>('.desk .task:not([hidden])')
  if (!task) return
  const slot = task.closest<HTMLElement>('.decisionSlot')
  const sidebar = !!slot?.clientHeight
  // The slot gives the settled edge even during a slide. A tally,
  // icon or late heading must not restart just one side of that slide.
  const top = (sidebar ? slot : task).getBoundingClientRect().top
  if (sidebar && old?.task === task && old.top === top) return old
  old?.stop?.()
  const next: PanelSlot = { task, sidebar, top }
  if (!old || old.sidebar !== sidebar) return next
  const distance = old.top - top
  const delta = sidebar ? distance : Math.max(-4, Math.min(4, distance))
  // Back can restore the original slot before the slide's first frame.
  // The task is already there, but the feeds still have the old offsets.
  if (sidebar) feeds.get(task.closest('.desk')!)?.forEach(resize => resize())
  if (Math.abs(delta) < 2) return next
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

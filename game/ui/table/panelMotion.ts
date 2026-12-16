import { glide, type Glide } from './glide.ts'

export type PanelSlot = { top: number; stop?: () => void }

// Lay out the mat, feeds and buttons once. Give the replacement panel
// a short entrance without moving new actions through the toolbar.
export function fitPanel(arena: HTMLElement, old: PanelSlot | undefined, time: number) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const task = table.querySelector<HTMLElement>('.desk > .task:not([hidden])')
  if (!task) return
  const top = task.getBoundingClientRect().top
  const next: PanelSlot = { top }
  const delta = old ? Math.max(-8, Math.min(8, old.top - top)) : 0
  if (Math.abs(delta) < 1) return next
  const move = glide(task, undefined, 0, delta, time)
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
    const motion = glide(el, prior, 0, dy, 180)
    if (motion) moves.set(el, motion)
    else moves.delete(el)
  }
}

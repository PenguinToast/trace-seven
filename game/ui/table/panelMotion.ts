import { glide, type Glide } from './glide.ts'

type Reveal = { page: HTMLElement; center: number; height: number; pageHeight: number; glide?: Glide }
export type PanelSlot = { task: HTMLElement; sidebar: boolean; turn: boolean; top: number; reveal?: Reveal; stop?: () => void }

// The two sides of the feed/decision boundary should travel together.
const slideTime = 180
// Keep interactive layout changes independent of playback speed.
export const matSlideTime = 205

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

// Lay out at the final size. A stationary slot clips the live panel at
// the tools so the next action never has to wait for the previous one.
export function fitPanel(arena: HTMLElement, old?: PanelSlot, scrollingMat = false) {
  const table = arena.parentElement!
  if (table.matches('.replay, [data-viewing]')) return
  const task = table.querySelector<HTMLElement>('.desk .task:not([hidden])')
  if (!task) return
  const slot = task.closest<HTMLElement>('.decisionSlot')
  const slotted = !!slot?.clientHeight
  const sidebar = slotted && getComputedStyle(slot).getPropertyValue('--panel-layout').trim() !== 'stacked'
  const turn = slotted && !sidebar && slot.parentElement!.hasAttribute('data-turn-panel')
  // The slot gives the settled edge even during a slide. A tally,
  // icon or late heading must not restart just one side of that slide.
  const top = (slotted ? slot : task).getBoundingClientRect().top
  const bar = slotted && !sidebar && !turn
  const reveal = bar ? fitReveal(table, old?.reveal) : undefined
  if (slotted && old?.task === task && old.top === top && old.sidebar === sidebar && old.turn === turn) {
    old.reveal = reveal
    return old
  }
  old?.stop?.()
  const next: PanelSlot = { task, sidebar, turn, top, reveal }
  if (!old || old.sidebar !== sidebar) return next
  const distance = old.top - top
  const slideTurn = turn && old.turn
  const delta = sidebar || slideTurn || (bar && old.task === task) ? distance : Math.max(-4, Math.min(4, distance))
  // Back can restore the original slot before the slide's first frame.
  // The task is already there, but the feeds still have the old offsets.
  if (sidebar) feeds.get(task.closest('.desk')!)?.forEach(resize => resize())
  // The scan supplies the entrance. Keep access choices in the visible
  // part of the slot, including picks that were already face up.
  if (Math.abs(delta) < 2 || task.hasAttribute('data-accessing')) return next
  const move = glide(task, undefined, 0, delta, slideTurn ? matSlideTime : slideTime)
  if (!move) return next
  // Extend the crop, not the content box or the scroll range. This
  // keeps even a scrolled hand visible beneath the rising edge.
  const extend = slideTurn && delta > 0 && scrollingMat
  if (slideTurn) table.setAttribute('data-turn-slide', '')
  if (extend) arena.style.setProperty('--panel-overlap', delta + 'px')
  const finish = () => {
    if (slideTurn) table.removeAttribute('data-turn-slide')
    if (extend) arena.style.removeProperty('--panel-overlap')
    next.stop = undefined
  }
  next.stop = () => {
    next.top = top + delta * (1 - (move.move.effect?.getComputedTiming().progress ?? 1))
    move.move.cancel()
    finish()
  }
  if (slideTurn) {
    const done = () => { if (next.stop) finish() }
    void move.move.finished.then(done, done)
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
